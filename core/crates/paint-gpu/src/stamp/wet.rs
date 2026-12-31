//! A wet dab owns two immutable GPU planes. Source versions are addressed
//! by document tile identity so pressure and colour survive atlas movement.
use super::*;
use paint_ops::{PendingCoverage, WetGrid};
use std::collections::HashMap;
use wgpu::util::DeviceExt;
const BATCH: usize = 64;
#[derive(Default, Debug)]
pub(super) struct Cache {
    state: Option<State>,

    // Immutable pre-stroke tiles can recur for dozens of pressure dabs.
    // Retain at most 64 MiB of CPU uploads, invalidated by stroke identity.
    base_stroke: u64,
    base: HashMap<u64, (wgpu::Buffer, u64)>,
    base_bytes: u64,
    slots: HashMap<u64, Weak<SnapshotTile>>,
}
#[derive(Debug)]
struct State {
    pipe: wgpu::ComputePipeline,
    gather: wgpu::ComputePipeline,
    mixer: wgpu::ComputePipeline,
    weights: wgpu::Buffer,
    settings: wgpu::Buffer,
    requests: wgpu::Buffer,
    samples: wgpu::Buffer,
    params: wgpu::Buffer,
    carrier: wgpu::Buffer,
    original: wgpu::Buffer,
    material: wgpu::Buffer,
    mask: Option<Arc<[u8]>>,
    grain: Option<Arc<Vec<f32>>>,
}
impl Cache {
    fn source(&self, id: u64) -> Option<(wgpu::Buffer, u64)> {
        let tile = self.slots.get(&id)?.upgrade()?;
        let guard = tile.page.device.lock().ok()?;
        let buffer = guard.as_ref()?.1.as_ref()?.clone();
        Some((buffer, tile.page.physical_slot(tile.index) as u64 * TILE))
    }
}
impl Gpu {
    fn trim_wet_pages(&self, cache: &mut super::Cache, resident_tiles: usize) {
        // Start packing sparse pages before hitting the soft threshold.
        // On discrete devices allow
        // the packed working set up to half the document cache (1 GiB max).
        // This is a shared ceiling across strokes, not a per-stroke allocation.
        const SOFT: u64 = 384 * 1024 * 1024;
        let budget = if self.discrete {
            (resident_tiles as u64)
                .saturating_mul(TILE / 2)
                .clamp(SOFT, 1024 * 1024 * 1024)
        } else {
            SOFT
        };
        let mut bytes = 0;
        let mut candidates = Vec::new();
        cache.snapshots.retain(|weak| {
            let Some(page) = weak.upgrade() else {
                return false;
            };
            if page.host.get().is_some() {
                return false;
            }
            if !page.requested.load(Ordering::Acquire) {
                bytes += page.bytes.load(Ordering::Acquire);
                if page
                    .wet_slots
                    .as_ref()
                    .is_some_and(|slots| slots.get().is_none())
                {
                    candidates.push(page);
                }
            }
            true
        });
        if bytes <= SOFT * 2 / 3 {
            return;
        }

        // Batch copies, retaining the page locks until queue submission. A CPU
        // reader cannot see the compact offsets before the GPU copy is ordered.
        for batch in candidates.chunks(16) {
            let mut held = Vec::new();
            let mut encoder = None;
            for page in batch {
                let mut slots = vec![u8::MAX; page.live.len()];
                let mut count = 0usize;
                for (i, weak) in page.live.iter().enumerate() {
                    if weak.get().is_some_and(|w| w.strong_count() > 0) {
                        slots[i] = count as u8;
                        count += 1;
                    }
                }
                if count == 0 || count * 4 > slots.len() * 3 {
                    continue;
                }
                let mut guard = page.device.lock().unwrap_or_else(|e| e.into_inner());
                if page.requested.load(Ordering::Acquire) {
                    continue;
                }
                let Some((_, Some(buffer))) = guard.as_mut() else {
                    continue;
                };
                let size = count as u64 * TILE;
                let compact = self.wet_buffer(size, U::STORAGE | U::COPY_SRC | U::COPY_DST);
                let cmd = encoder
                    .get_or_insert_with(|| self.device.create_command_encoder(&Default::default()));
                let mut i = 0;
                while i < slots.len() {
                    if slots[i] == u8::MAX {
                        i += 1;
                        continue;
                    }
                    let first = i;
                    while i < slots.len() && slots[i] != u8::MAX {
                        i += 1;
                    }
                    cmd.copy_buffer_to_buffer(
                        buffer,
                        first as u64 * TILE,
                        &compact,
                        u64::from(slots[first]) * TILE,
                        (i - first) as u64 * TILE,
                    );
                }
                bytes -= page.bytes.swap(size, Ordering::AcqRel) - size;
                *buffer = compact;
                let _ = page
                    .wet_slots
                    .as_ref()
                    .unwrap()
                    .set(slots.into_boxed_slice());
                held.push(guard);
            }
            if let Some(cmd) = encoder {
                self.queue.submit([cmd.finish()]);
                self.submissions.fetch_add(1, Ordering::Relaxed);
            }
            drop(held);
            if bytes <= SOFT {
                return;
            }
        }
        if bytes <= budget {
            return;
        }
        let mut retire = Vec::new();
        for weak in &cache.snapshots {
            let Some(page) = weak.upgrade() else { continue };
            if page.requested.load(Ordering::Acquire) {
                continue;
            }
            bytes = bytes.saturating_sub(page.bytes.load(Ordering::Acquire));
            retire.push(page);
            if bytes <= budget {
                break;
            }
        }
        Snapshot::prefetch(&retire);
    }

    fn wet_buffer(&self, size: u64, usage: U) -> wgpu::Buffer {
        self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Wet dab"),
            size,
            usage,
            mapped_at_creation: false,
        })
    }
    pub(super) fn prepare_wet_pipelines(&self) -> Option<&WetPipelines> {
        self.wet_pipelines.get_or_init(|| self.compile_wet_pipelines()).as_ref()
    }

    fn compile_wet_pipelines(&self) -> Option<WetPipelines> {
        self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Wet ink"),
                source: wgpu::ShaderSource::Wgsl(include_str!("wet.wgsl").into()),
            });
        let pipe = self
            .device
            .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("Wet ink"),
                layout: None,
                module: &module,
                entry_point: Some("main"),
                compilation_options: Default::default(),
                cache: None,
            });
        let gather_module = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Wet pickup gather"),
                source: wgpu::ShaderSource::Wgsl(include_str!("wet_pickup.wgsl").into()),
            });
        let gather = self
            .device
            .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("Wet pickup gather"),
                layout: None,
                module: &gather_module,
                entry_point: Some("main"),
                compilation_options: Default::default(),
                cache: None,
            });
        let module = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Resident wet carrier"),
                source: wgpu::ShaderSource::Wgsl(include_str!("wet_mix.wgsl").into()),
            });
        let mixer = self
            .device
            .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("Resident wet carrier"),
                layout: None,
                module: &module,
                entry_point: Some("main"),
                compilation_options: Default::default(),
                cache: None,
            });
        if let Some(e) = pollster::block_on(self.device.pop_error_scope()) {
            eprintln!("Wet ink: {e}");
            return None;
        }
        Some((pipe, gather, mixer))
    }

    fn wet_state(&self, pipelines: &WetPipelines) -> State {
        let (pipe, gather, mixer) = pipelines.clone();
        State {
            pipe,
            gather,
            mixer,
            weights: self.wet_buffer(TILE, U::STORAGE | U::COPY_DST),
            settings: self.wet_buffer(16, U::UNIFORM | U::COPY_DST),
            requests: self.wet_buffer(256 * 1024, U::STORAGE | U::COPY_DST),
            samples: self.wet_buffer(16384 * 16, U::STORAGE | U::COPY_DST),
            params: self.wet_buffer(96, U::UNIFORM | U::COPY_DST),
            original: self.wet_buffer(BATCH as u64 * TILE, U::STORAGE | U::COPY_DST),
            carrier: self.wet_buffer(TILE, U::STORAGE | U::COPY_DST),
            material: self.wet_buffer(2 * PAPER_BYTES, U::STORAGE | U::COPY_DST),
            mask: None,
            grain: None,
        }
    }
    fn wet_page(
        self: &Arc<Self>,
        stroke_id: u64,
        cache: &mut super::Cache,
        buffer: wgpu::Buffer,
        tiles: &[StampTile],
        channel: usize,
        occupancy: Option<&wgpu::Buffer>,
    ) -> Vec<PendingCoverage> {
        let page = Arc::new(Snapshot {
            stroke_id,
            summary: occupancy.map(|buffer| summary::Summary::new(buffer, 0)),
            wet_slots: Some(OnceLock::new()),
            pool: Weak::new(),
            smear: true,
            tile_bytes: TILE,
            bytes: AtomicU64::new(buffer.size()),
            device: Mutex::new(Some((self.clone(), Some(buffer)))),
            requested: AtomicBool::new(false),
            live: (0..tiles.len()).map(|_| OnceLock::new()).collect(),
            host: OnceLock::new(),
        });
        cache.snapshots.push_back(Arc::downgrade(&page));
        tiles
            .iter()
            .enumerate()
            .map(|(index, t)| {
                let tile = Arc::new(SnapshotTile {
                    index,
                    page: page.clone(),
                    values: OnceLock::new(),
                    planned: AtomicU64::new(0),
                    stripe: Default::default(),
                });
                let _ = page.live[index].set(Arc::downgrade(&tile));
                cache
                    .wet
                    .slots
                    .insert(t.next[channel], Arc::downgrade(&tile));
                PendingCoverage {
                    page: tile,
                    flags: if channel == 0 && t.versions[1] != 0 {
                        5 | 8
                    } else {
                        5
                    },
                }
            })
            .collect()
    }
    pub(crate) fn run_wet(
        self: &Arc<Self>,
        s: &Stamp<'_>,
        grid: &WetGrid<'_>,
        tiles: &[StampTile],
        fetch: &dyn Fn(usize, usize) -> Option<Vec<Rgba>>,
    ) -> Option<Vec<(PendingCoverage, Option<PendingCoverage>)>> {
        if s.tip_burn.is_some()
            || s.paired.is_some()
            || s.darken.is_some()
            || s.erase
            || tiles.is_empty()
            || tiles.len() > 4096
            || s.mask.map_or(0, |v| v.len()) > PAPER_BYTES as usize
            || s.paper.map_or(0, |v| v.len()) > PAPER_BYTES as usize / 4
            || grid.edge == 0
            || grid.edge > 64
            || (grid.device.is_none() && grid.ink.len() != grid.edge as usize * grid.edge as usize)
            || grid.diameter.iter().any(|&v| v <= 0.)
            || s.mask.map_or(0, |v| v.len() as u64) != u64::from(s.image[0]) * u64::from(s.image[1])
            || s.paper.map_or(0, |v| v.len() as u64)
                != u64::from(s.period[0]) * u64::from(s.period[1])
            || !s.selection.is_empty()
            || self.failed.load(Ordering::Acquire)
        {
            return None;
        }
        // A first stroke racing warmup joins the same compilation outside the lock.
        let pipelines = self.prepare_wet_pipelines()?;
        let mut cache = self.stamps.lock().ok()?;
        if cache.wet.state.is_none() {
            cache.wet.state = Some(self.wet_state(pipelines));
        }
        if cache.wet.base_stroke != s.stroke_id {
            cache.wet.base.clear();
            cache.wet.base_bytes = 0;
            cache.wet.base_stroke = s.stroke_id;
        }
        // The caller has now released the versions overwritten by the last dab.
        self.trim_wet_pages(&mut cache, grid.resident_tiles);
        let state = cache.wet.state.as_mut()?;
        if let Some(mask) = s
            .mask
            .filter(|m| state.mask.as_ref().is_none_or(|old| !Arc::ptr_eq(old, m)))
        {
            let mut bytes = mask.to_vec();
            bytes.resize(bytes.len().next_multiple_of(4), 0);
            self.queue
                .write_buffer(&state.material, PAPER_BYTES, &bytes);
            state.mask = Some(mask.clone());
        }
        if let Some(grain) = s
            .paper
            .filter(|m| state.grain.as_ref().is_none_or(|old| !Arc::ptr_eq(old, m)))
        {
            self.queue
                .write_buffer(&state.material, 0, bytemuck::cast_slice(grain));
            state.grain = Some(grain.clone());
        }
        let (pressure, opacity) = s.cap.unwrap_or_default();
        let mut params = s.bounds.to_vec();
        for pair in [s.center, s.profile, s.rotation, grid.diameter] {
            params.extend(pair.map(f32::to_bits));
        }
        params.extend(s.image);
        params.extend(s.period);
        params.extend([s.paper_depth, s.flow, pressure, opacity].map(f32::to_bits));
        params.extend(s.white);
        params.extend([grid.edge, u32::from(s.cap.is_some())]);
        self.queue
            .write_buffer(&state.params, 0, bytemuck::cast_slice(&params));
        let deposit = if let Some(handle) = grid.device {
            let ink = handle.as_any().downcast_ref::<Ink>()?;
            if !Arc::ptr_eq(self, &ink.gpu)
                || ink.deposit.size() != u64::from(grid.edge).pow(2) * 16
            {
                return None;
            }
            ink.deposit.clone()
        } else {
            self.queue
                .write_buffer(&state.carrier, 0, bytemuck::cast_slice(grid.ink));
            state.carrier.clone()
        };
        let mut out = Vec::with_capacity(tiles.len());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let original = state.original.clone();
        let mut reused = 0;
        cache.wet.slots.retain(|_, t| t.strong_count() > 0);
        for (batch, chunk) in tiles.chunks(BATCH).enumerate() {
            let size = chunk.len() as u64 * TILE;
            let usage = U::STORAGE | U::COPY_SRC | U::COPY_DST;
            let current = self.wet_buffer(size, usage);
            let ledger = self.wet_buffer(if s.cap.is_some() { size } else { 16 }, usage);
            let mut meta = Vec::with_capacity(chunk.len());
            let mut uploads = Vec::new();
            let mut upload_data = Vec::new();
            let mut bases = Vec::new();
            for (index, tile) in chunk.iter().enumerate() {
                let mut flags = 0;
                for (k, target) in [&current, &original, &ledger].into_iter().enumerate() {
                    if k == 2 && s.cap.is_none() {
                        continue;
                    }
                    let id = tile.versions[k];
                    if id == 0 {
                        continue;
                    }
                    flags |= 1 << k;
                    let dst = index as u64 * TILE;
                    if k == 1 && id == tile.versions[0] {
                        // Queued CPU uploads must precede this copy too.
                        uploads.push((None, target, dst));
                    } else if let Some((src, offset)) = cache.wet.base.get(&id) {
                        encoder.copy_buffer_to_buffer(src, *offset, target, dst, TILE);
                        reused += 1;
                    } else if let Some((src, offset)) = cache.wet.source(id) {
                        encoder.copy_buffer_to_buffer(&src, offset, target, dst, TILE);
                        reused += 1;
                    } else {
                        let data = fetch(batch * BATCH + index, k)?;
                        if data.len() != 4096 {
                            return None;
                        }
                        if k != 2 && id == tile.versions[1] {
                            bases.push((id, upload_data.len() as u64 * 16));
                        }
                        uploads.push((Some(upload_data.len() as u64 * 16), target, dst));
                        upload_data.extend(data);
                    }
                }
                meta.push([tile.xy[0], tile.xy[1], flags, 0]);
            }
            let stage = (!upload_data.is_empty()).then(|| {
                self.device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("Wet base"),
                        contents: bytemuck::cast_slice(&upload_data),
                        usage: U::COPY_SRC,
                    })
            });
            if let Some(buffer) = &stage {
                if !bases.is_empty() && buffer.size() <= 64 * 1024 * 1024 {
                    if cache.wet.base_bytes + buffer.size() > 64 * 1024 * 1024 {
                        cache.wet.base.clear();
                        cache.wet.base_bytes = 0;
                    }
                    cache.wet.base_bytes += buffer.size();
                    for (id, offset) in bases {
                        cache.wet.base.insert(id, (buffer.clone(), offset));
                    }
                }
            }
            for (offset, target, dst) in uploads {
                if let Some(src) = offset {
                    encoder.copy_buffer_to_buffer(stage.as_ref()?, src, target, dst, TILE);
                } else {
                    encoder.copy_buffer_to_buffer(&current, dst, target, dst, TILE);
                }
            }
            let desc = self
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Wet tiles"),
                    contents: bytemuck::cast_slice(&meta),
                    usage: U::STORAGE,
                });
            let state = cache.wet.state.as_ref()?;
            let occupancy = self.wet_buffer(
                summary::wet_flag_bytes(chunk.len()),
                U::STORAGE | U::COPY_SRC | U::COPY_DST,
            );
            encoder.clear_buffer(&occupancy, 0, None);
            let bindings = [
                &state.params,
                &desc,
                &state.material,
                &deposit,
                &current,
                &ledger,
                &original,
                &occupancy,
            ];
            let entries: Vec<_> = bindings
                .iter()
                .enumerate()
                .map(|(i, b)| wgpu::BindGroupEntry {
                    binding: i as u32,
                    resource: b.as_entire_binding(),
                })
                .collect();
            let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Wet ink"),
                layout: &state.pipe.get_bind_group_layout(0),
                entries: &entries,
            });
            {
                let mut pass = encoder.begin_compute_pass(&Default::default());
                pass.set_pipeline(&state.pipe);
                pass.set_bind_group(0, &group, &[]);
                pass.dispatch_workgroups(4, 4, chunk.len() as u32);
            }
            let images =
                self.wet_page(s.stroke_id, &mut cache, current, chunk, 0, Some(&occupancy));
            let mut ledgers = s
                .cap
                .map(|_| self.wet_page(s.stroke_id, &mut cache, ledger, chunk, 1, None))
                .unwrap_or_default()
                .into_iter();
            out.extend(images.into_iter().map(|v| (v, ledgers.next())));
        }
        self.queue.submit([encoder.finish()]);
        self.submissions.fetch_add(1, Ordering::Relaxed);
        cache.reused += reused;
        cache.batches += tiles.len().div_ceil(BATCH) as u64;
        Some(out)
    }
    pub(crate) fn mix_wet(
        self: &Arc<Self>,
        input: paint_ops::WetMixInput<'_>,
        fetch: &dyn Fn(usize) -> Option<Rgba>,
    ) -> Option<paint_ops::WetHandle> {
        let taps = input.taps;
        if taps.is_empty()
            || taps.len() > 16384
            || taps.len() != input.weights.len() * 4
            || self.failed.load(Ordering::Acquire)
        {
            return None;
        }
        let mut cache = self.stamps.lock().ok()?;
        cache.wet.state.as_ref()?;
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let mut pages: HashMap<wgpu::Buffer, Vec<[u32; 2]>> = HashMap::new();
        let mut previous = None;
        let mut host = vec![[0f32; 4]; taps.len()];
        let mut seeded = false;
        for (i, &(id, offset)) in taps.iter().enumerate() {
            if id == 0 {
                if offset == 1 {
                    host[i] = [1.; 4];
                    seeded = true;
                }
                continue;
            }
            if offset >= 4096 {
                return None;
            }
            if previous.as_ref().is_none_or(|(last, _)| *last != id) {
                previous = Some((id, cache.wet.source(id)));
            }
            if let Some((buffer, base)) = &previous.as_ref()?.1 {
                pages
                    .entry(buffer.clone())
                    .or_default()
                    .push([(*base / 16) as u32 + offset, i as u32]);
            } else {
                host[i] = fetch(i)?;
                seeded = true;
            }
        }
        let state = cache.wet.state.as_mut()?;
        if seeded {
            self.queue
                .write_buffer(&state.samples, 0, bytemuck::cast_slice(&host));
        } else {
            encoder.clear_buffer(&state.samples, 0, Some(host.len() as u64 * 16));
        }
        if !pages.is_empty() {
            let align =
                (self.device.limits().min_storage_buffer_offset_alignment as usize / 8).max(1);
            let mut requests = Vec::with_capacity(taps.len() + pages.len() * align);
            let mut batches = Vec::with_capacity(pages.len());
            for (buffer, entries) in pages {
                requests.resize(requests.len().next_multiple_of(align), [0u32; 2]);
                batches.push((buffer, requests.len() as u64 * 8, entries.len() as u64));
                requests.extend(entries);
            }
            let bytes = bytemuck::cast_slice(&requests);
            if state.requests.size() < bytes.len() as u64 {
                state.requests = self.wet_buffer(
                    bytes.len().next_power_of_two() as u64,
                    U::STORAGE | U::COPY_DST,
                );
            }
            self.queue.write_buffer(&state.requests, 0, bytes);
            let layout = state.gather.get_bind_group_layout(0);
            {
                let mut pass = encoder.begin_compute_pass(&Default::default());
                pass.set_pipeline(&state.gather);
                for (source, offset, n) in batches {
                    let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("Wet pickup page"),
                        layout: &layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: source.as_entire_binding(),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                    buffer: &state.requests,
                                    offset,
                                    size: wgpu::BufferSize::new(n * 8),
                                }),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: state.samples.as_entire_binding(),
                            },
                        ],
                    });
                    pass.set_bind_group(0, &group, &[]);
                    pass.dispatch_workgroups(n.div_ceil(64) as u32, 1, 1);
                }
            }
        }
        let n = input.weights.len() as u64;
        let prior = if let Some(handle) = input.prior {
            let ink = handle.as_any().downcast_ref::<Ink>()?;
            if !Arc::ptr_eq(self, &ink.gpu) || ink.carry.size() != n * 16 {
                return None;
            }
            &ink.carry
        } else {
            if input.initial.len() != n as usize {
                return None;
            }
            self.queue
                .write_buffer(&state.carrier, 0, bytemuck::cast_slice(input.initial));
            &state.carrier
        };
        self.queue
            .write_buffer(&state.settings, 0, bytemuck::cast_slice(&input.settings));
        self.queue
            .write_buffer(&state.weights, 0, bytemuck::cast_slice(input.weights));
        let carry = self.wet_buffer(n * 16, U::STORAGE | U::COPY_SRC);
        let deposit = self.wet_buffer(n * 16, U::STORAGE | U::COPY_SRC);
        let buffers = [
            prior,
            &state.samples,
            &state.weights,
            &state.settings,
            &carry,
            &deposit,
        ];
        let entries: Vec<_> = buffers
            .iter()
            .enumerate()
            .map(|(i, b)| wgpu::BindGroupEntry {
                binding: i as u32,
                resource: b.as_entire_binding(),
            })
            .collect();
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Wet carrier"),
            layout: &state.mixer.get_bind_group_layout(0),
            entries: &entries,
        });
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&state.mixer);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(n.div_ceil(64) as u32, 1, 1);
        }
        self.queue.submit([encoder.finish()]);
        self.submissions.fetch_add(1, Ordering::Relaxed);
        Some(Arc::new(Ink {
            retained: OnceLock::new(),
            gpu: self.clone(),
            carry,
            deposit,
        }))
    }
}
#[derive(Debug)]
pub(super) struct Ink {
    pub(super) retained: OnceLock<Vec<Rgba>>,
    pub(super) gpu: Arc<Gpu>,
    pub(super) carry: wgpu::Buffer,
    deposit: wgpu::Buffer,
}
impl paint_ops::WetDeviceInk for Ink {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn read(&self, deposit: bool) -> Result<Vec<Rgba>, String> {
        if !deposit {
            if let Some(saved) = self.retained.get() {
                return Ok(saved.clone());
            }
        }
        let source = if deposit { &self.deposit } else { &self.carry };
        let read = self
            .gpu
            .wet_buffer(source.size(), U::COPY_DST | U::MAP_READ);
        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(source, 0, &read, 0, source.size());
        self.gpu.queue.submit([encoder.finish()]);
        self.gpu.submissions.fetch_add(1, Ordering::Relaxed);
        self.gpu.read_mapped(&read, source.size(), |bytes| {
            Ok(bytemuck::cast_slice(bytes).to_vec())
        })
    }
}
