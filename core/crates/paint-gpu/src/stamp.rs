use super::*;
mod wet;
pub(super) type WetPipelines = (wgpu::ComputePipeline, wgpu::ComputePipeline, wgpu::ComputePipeline);
mod summary;
const MAX_CACHED_ROWS: u32 = 52;
use paint_ops::{Stamp, StampResult, StampTile};
use wgpu::BufferUsages as U;
const PAPER_BYTES: u64 = 2048 * 2048 * 4;
const PAGE: usize = 512;
pub(super) const SCALAR_PAGE: usize = PAGE * 2;
const TILE: u64 = 65536;
#[derive(Debug, Default)]
pub(super) struct Cache {
    wet: wet::Cache,
    atlas: Option<Atlas>,
    scratch: PageScratch,
    warm_lease: Option<Arc<()>>,
    invalid: bool,
    tried_large: bool,
    pool: Arc<SnapshotPool>,
    snapshots: std::collections::VecDeque<Weak<Snapshot>>,
    smear_sources: std::collections::HashMap<u64, (Weak<Snapshot>, u64, Rgba)>,
    batches: u64,
    reused: u64,
}
// All scratch is page-bounded and reused by paint, erase and smudge.
// write_buffer copies its input before returning; no in-flight references.
#[derive(Debug, Default)]
struct PageScratch {
    slots: Vec<usize>,
    taken: Vec<bool>,
    descriptors: Vec<[u32; 4]>,
    taps: Vec<[u32; 4]>,
    lookup: std::collections::HashMap<u64, usize>,
    alpha: Vec<f32>,
    pairs: Vec<[f32; 2]>,
}
#[derive(Debug)]
struct Atlas {
    material_uploads: u64,
    pipeline: wgpu::ComputePipeline,
    group: wgpu::BindGroup,
    scalar_group: wgpu::BindGroup,
    buffers: Vec<wgpu::Buffer>,
    read: wgpu::Buffer,
    versions: Vec<[u64; 3]>,
    second_mask: Option<Arc<[u8]>>,
    mask: Option<Arc<[u8]>>,
    paper: Option<Arc<Vec<f32>>>,
    // A toroidal address space preserves slots during small translations.
    side: u32,
    compact: bool,
}
// Immutable pages keep the live atlas free to overwrite its working slots.
// The page never takes the stamp cache lock, including when an upload miss
// needs to resolve a version during a later dispatch.
const SNAPSHOT_TILES: usize = 64;
const SNAPSHOT_BYTES: u64 = SNAPSHOT_TILES as u64 * TILE / 4;
#[derive(Debug)]
struct SnapshotPool(Mutex<Vec<wgpu::Buffer>>);
impl Default for SnapshotPool {
    fn default() -> Self {
        Self(Mutex::new(Vec::new()))
    }
}
impl SnapshotPool {
    fn take(&self, size: u64) -> Option<wgpu::Buffer> {
        let mut pool = self.0.lock().ok()?;
        let index = pool.iter().rposition(|b| b.size() == size)?;
        Some(pool.swap_remove(index))
    }
    fn recycle(&self, buffer: wgpu::Buffer) {
        if let Ok(mut pool) = self.0.lock() {
            if pool.len() < 32 && buffer.size() == SNAPSHOT_BYTES {
                pool.push(buffer);
            }
        }
    }
}
#[derive(Debug)]
struct Snapshot {
    stroke_id: u64,
    summary: Option<summary::Summary>,
    wet_slots: Option<OnceLock<Box<[u8]>>>,
    pool: Weak<SnapshotPool>,
    smear: bool,
    tile_bytes: u64,
    bytes: AtomicU64,
    device: Mutex<Option<(Arc<Gpu>, Option<wgpu::Buffer>)>>,
    requested: AtomicBool,
    live: Vec<OnceLock<Weak<SnapshotTile>>>,
    host: OnceLock<Result<(), String>>,
}
#[derive(Debug)]
struct SnapshotTile {
    index: usize,
    page: Arc<Snapshot>,
    values: OnceLock<Arc<Vec<f32>>>,
    planned: AtomicU64,
    stripe: Mutex<Vec<(u64, Box<[Rgba]>)>>,
}
impl Cache {
    pub(super) fn has_snapshots(&self, id: u64) -> bool {
        self.snapshots.iter().rev().filter_map(Weak::upgrade).any(|p| p.stroke_id == id)
    }
}
impl Drop for Snapshot {
    fn drop(&mut self) {
        if let Some((_, Some(buffer))) = self
            .device
            .get_mut()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            if let Some(pool) = self.pool.upgrade() {
                pool.recycle(buffer);
            }
        }
    }
}
impl Snapshot {
    // Read under the device lock so the buffer and its offsets always match.
    fn physical_slot(&self, index: usize) -> usize {
        if let Some(map) = self.wet_slots.as_ref().and_then(|m| m.get()) {
            return usize::from(map[index]);
        }
        self.summary.as_ref().map_or(index, |s| s.slot(index))
    }

    // Gather only the surviving slots of immutable device-local pages. Keep
    // each transfer bounded even when a long stroke is committed at once.
    fn prefetch(pages: &[Arc<Self>]) {
        for batch in pages.chunk_by(|a, b| a.tile_bytes == b.tile_bytes) {
            let mut remaining = batch;
            while !remaining.is_empty() {
                // Charge packed bytes rather than full allocation count. Long
                // diagonals often leave fewer than eight live slots per page.
                let count = summary::batch_len(remaining, |p| p.bytes.load(Ordering::Acquire));
                let (group, rest) = remaining.split_at(count);
                remaining = rest;
                let tile_bytes = group[0].tile_bytes;
                let mut sources = Vec::new();
                let mut slots = Vec::new();
                let mut gpu = None;
                for page in group {
                    if page.requested.swap(true, Ordering::AcqRel) {
                        continue;
                    }
                    let guard = page.device.lock().unwrap_or_else(|e| e.into_inner());
                    let Some((owner, Some(buffer))) = guard.as_ref() else {
                        continue;
                    };
                    gpu = Some(owner.clone());
                    let first_slot = slots.len();
                    for (i, entry) in page.live.iter().enumerate() {
                        if let Some(link) = entry.get().filter(|v| v.strong_count() > 0) {
                            let slot = page.physical_slot(i);
                            slots.push((sources.len(), slot, link.clone()));
                        }
                    }
                    if slots.len() == first_slot {
                        // All owners vanished while this group was being gathered.
                        let _ = page.host.set(Ok(()));
                        continue;
                    }
                    sources.push((
                        Arc::downgrade(page),
                        buffer.clone(),
                        (slots.len() - first_slot) as u64 * tile_bytes,
                    ));
                }
                let Some(gpu) = gpu else { continue };
                if slots.is_empty() {
                    continue;
                }
                let size = slots.len() as u64 * tile_bytes;
                let stage = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Live coverage readback"),
                    size,
                    usage: U::COPY_DST | U::MAP_READ,
                    mapped_at_creation: false,
                });
                let mut encoder = gpu.device.create_command_encoder(&Default::default());
                let mut first = 0;
                while first < slots.len() {
                    let (src, i, _) = slots[first];
                    let mut end = first + 1;
                    while end < slots.len()
                        && slots[end].0 == src
                        && slots[end].1 == i + end - first
                    {
                        end += 1;
                    }
                    encoder.copy_buffer_to_buffer(
                        &sources[src].1,
                        i as u64 * tile_bytes,
                        &stage,
                        first as u64 * tile_bytes,
                        (end - first) as u64 * tile_bytes,
                    );
                    first = end;
                }
                gpu.queue.submit([encoder.finish()]);
                gpu.submissions.fetch_add(1, Ordering::Relaxed);
                gpu.mapped_bytes.fetch_add(size, Ordering::Relaxed);
                // Queue order guarantees that the gather reads the previous
                // version before a later dispatch reuses its allocation. Smudge
                // neighbors can still reference the source, so keep those pinned.
                let mut targets = Vec::with_capacity(sources.len());
                for (weak, _, bytes) in sources {
                    if let Some(page) = weak.upgrade() {
                        if !page.smear {
                            let mut guard = page.device.lock().unwrap_or_else(|e| e.into_inner());
                            if let Some((_, buffer)) = guard.as_mut() {
                                if let (Some(pool), Some(buffer)) =
                                    (page.pool.upgrade(), buffer.take())
                                {
                                    pool.recycle(buffer);
                                }
                            }
                        }
                        page.bytes.store(
                            bytes
                                + if page.smear {
                                    page.bytes.load(Ordering::Acquire)
                                } else {
                                    0
                                },
                            Ordering::Release,
                        );
                    }
                    targets.push(weak);
                }
                let buffer = stage.clone();
                stage
                    .slice(..)
                    .map_async(wgpu::MapMode::Read, move |status| {
                        if status.is_ok() {
                            {
                                let mapped = buffer.slice(..).get_mapped_range();
                                let values = bytemuck::cast_slice::<u8, f32>(&mapped);
                                for ((_, _, slot), raw) in slots
                                    .iter()
                                    .zip(values.chunks_exact(tile_bytes as usize / 4))
                                {
                                    if let Some(tile) = slot.upgrade() {
                                        let _ = tile.values.set(Arc::new(raw.to_vec()));
                                    }
                                }
                            }
                            buffer.unmap();
                        }
                        for page in targets.iter().filter_map(Weak::upgrade) {
                            let _ = page
                                .host
                                .set(status.as_ref().map(|_| ()).map_err(|e| e.to_string()));
                            page.device.lock().unwrap_or_else(|e| e.into_inner()).take();
                        }
                    });
            }
        }
    }
    fn wait(&self) -> Result<(), String> {
        if self.host.get().is_none() {
            let gpu = self
                .device
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .as_ref()
                .map(|v| v.0.clone());
            if let Some(gpu) = gpu {
                let started = std::time::Instant::now();
                while self.host.get().is_none() {
                    gpu.device
                        .poll(wgpu::PollType::Poll)
                        .map_err(|e| e.to_string())?;
                    if started.elapsed().as_secs() >= 5 {
                        return Err("coverage page timeout".into());
                    }
                    std::thread::yield_now();
                }
                gpu.sync_reads.fetch_add(1, Ordering::Relaxed);
                gpu.map_wait_ns
                    .fetch_add(started.elapsed().as_nanos() as u64, Ordering::Relaxed);
            }
        }
        self.host
            .get()
            .ok_or("unavailable coverage snapshot")?
            .clone()
    }
}
impl paint_ops::CoveragePage for SnapshotTile {
    fn plan_rgba_rows(&self, mask:u64) {
        if self.page.wet_slots.is_some() && self.values.get().is_none() {
            self.planned.store(mask,Ordering::Release);
        }
    }
    fn read_rgba_span(&self, start:usize, out:&mut [Rgba])->Result<bool,String> {
        if self.page.wet_slots.is_none() || self.values.get().is_some() || out.is_empty()
            || start >= 4096 || out.len() > 4096-start {return Ok(false);}
        if start%64 + out.len()>64 {return Ok(false);}
        let bit=1u64<<(start/64);
        let lookup = |dst: &mut [Rgba]| {
            let rows = self.stripe.lock().unwrap_or_else(|e| e.into_inner());
            let Some((mask, data)) = rows.iter().find(|(mask, _)| mask & bit != 0) else {
                return false;
            };
            let offset = (mask & (bit - 1)).count_ones() as usize * 64 + start % 64;
            dst.copy_from_slice(&data[offset..offset + dst.len()]);
            true
        };
        if lookup(out) { return Ok(true); }
        if let Some(summary) = &self.page.summary {
            // Never hold a tile lock while waiting for a batch.
            let planned = self.planned.load(Ordering::Acquire) & bit != 0;
            summary.read_stripe(start, out.len(), planned)?;
            return Ok(lookup(out));
        }
        Ok(false)
    }
    fn rgba_empty(&self) -> Option<bool> {
        self.page.wet_slots.as_ref()?;
        Some(!self.page.summary.as_ref()?.flag(self.index, 1)?)
    }
    fn changed_from_stroke_base(&self, stroke_id: u64) -> Option<bool> {
        self.page.wet_slots.as_ref()?;
        if self.page.stroke_id != stroke_id { return None; }
        self.page.summary.as_ref()?.flag(self.index, 2)
    }
    fn changed_from_implicit(&self) -> Option<bool> {
        self.page.summary.as_ref()?.changed(self.index)
    }
    fn read(&self) -> Result<Arc<Vec<f32>>, String> {
        if !self.page.requested.load(Ordering::Acquire)
            && !self.page.summary.as_ref().is_some_and(summary::Summary::fault) {
            Snapshot::prefetch(std::slice::from_ref(&self.page));
        }
        self.page.wait()?;
        self.values
            .get()
            .cloned()
            .ok_or_else(|| "missing coverage tile".into())
    }
}
impl Gpu {
    pub(super) fn finish_snapshots(&self, stroke_id:u64, ink:Option<&paint_ops::WetHandle>) -> Result<(), String> {
        let pages: Vec<_> = self
            .stamps
            .lock()
            .map_err(|_| "coverage cache lock")?
            .snapshots
            .iter()
            .filter_map(Weak::upgrade)
            .filter(|page| page.stroke_id == stroke_id)
            .collect();
        let host: Vec<_> = pages.iter().filter(|p| p.summary.is_none()
            || p.requested.load(Ordering::Acquire)).cloned().collect();
        Snapshot::prefetch(&host);
        let carrier = ink.and_then(|i|i.as_any().downcast_ref::<wet::Ink>())
            .filter(|i| std::ptr::eq(self, i.gpu.as_ref()));
        summary::commit(self, &pages, carrier)?;
        for page in &host {
            page.wait()?;
        }
        Ok(())
    }
}
impl Atlas {
    fn slot(&self, xy: [u32; 2]) -> usize {
        ((xy[1] % self.side) * self.side + xy[0] % self.side) as usize
    }
}
impl Gpu {
    // Limit speculative VRAM to one unused atlas across all open documents.
    // The device owns the atlas after first use, or drops it on document close.
    pub(super) fn prepare_brushes(self: &Arc<Self>) {
        static UNUSED: Mutex<Weak<()>> = Mutex::new(Weak::new());
        let lease = Arc::new(());
        {
            let Ok(mut owner) = UNUSED.lock() else { return };
            if owner.upgrade().is_some() {
                return;
            }
            *owner = Arc::downgrade(&lease);
        }
        let weak = Arc::downgrade(self);
        let _ = std::thread::Builder::new()
            .name("brush-warmup".into())
            .spawn(move || {
                let Some(gpu) = weak.upgrade() else { return };
                {
                    let Ok(mut cache) = gpu.stamps.lock() else {
                        return;
                    };
                    if cache.invalid || cache.atlas.is_some() || gpu.failed.load(Ordering::Acquire)
                    {
                        return;
                    }
                    let Some(atlas) = gpu.atlas(32, None) else {
                        return;
                    };
                    // Empty bounds: exercise pipeline binding, lazy buffer clears
                    // and first dispatch without touching a document or its history.
                    let mut encoder = gpu.device.create_command_encoder(&Default::default());
                    encoder.clear_buffer(&atlas.buffers[0], 0, None);
                    encoder.clear_buffer(&atlas.buffers[1], 0, Some(16));
                    {
                        let mut pass = encoder.begin_compute_pass(&Default::default());
                        pass.set_pipeline(&atlas.pipeline);
                        pass.set_bind_group(0, &atlas.group, &[]);
                        pass.dispatch_workgroups(1, 1, 1);
                    }
                    gpu.queue.submit([encoder.finish()]);
                    cache.atlas = Some(atlas);
                    cache.warm_lease = Some(lease);
                }
                // Stage one scalar page off the input thread. Stop if drawing
                // already took the warm lease. Reuse the normal bounded pool.
                if let Ok(cache) = gpu.stamps.try_lock() {
                    let pool = cache.pool.clone();
                    let lease = cache.warm_lease.as_ref().map(Arc::downgrade);
                    drop(cache);
                    for _ in 0..SCALAR_PAGE / SNAPSHOT_TILES {
                        if lease.as_ref().is_none_or(|l| l.strong_count() == 0)
                            || gpu.failed.load(Ordering::Acquire) { break; }
                        pool.recycle(gpu.snapshot_buffer(SNAPSHOT_BYTES));
                    }
                }
                // Compilation must not hold the atlas lock or allocate wet planes.
                if !gpu.failed.load(Ordering::Acquire) {
                    let _ = gpu.prepare_wet_pipelines();
                }
            });
    }
    fn snapshot_buffer(&self, size: u64) -> wgpu::Buffer {
        self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Stroke coverage version"),
            size,
            usage: U::COPY_DST | U::COPY_SRC,
            mapped_at_creation: false,
        })
    }
    pub(super) fn material_uploads(&self) -> u64 {
        let cache = self.stamps.lock().unwrap_or_else(|e| e.into_inner());
        cache.atlas.as_ref().map_or(0, |a| a.material_uploads)
    }

    pub fn brush_stats(&self) -> (u64, u64) {
        let c = self.stamps.lock().unwrap_or_else(|e| e.into_inner());
        (c.batches, c.reused)
    }
    fn atlas(&self, side: u32, previous: Option<Atlas>) -> Option<Atlas> {
        let d = &self.device;
        let slots = u64::from(side) * u64::from(side);
        // Two scalar planes per compact slot fit four times as many
        // coordinates as the full-colour cache. Keep a matching base-alpha plane.
        let ledger_size = slots * TILE * 2;
        if ledger_size > u64::from(d.limits().max_storage_buffer_binding_size)
            || d.limits().max_storage_buffers_per_shader_stage < 8
        {
            return None;
        }
        d.push_error_scope(wgpu::ErrorFilter::Validation);
        d.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        // Growing the tile grid must not recompile the brush shader or
        // recreate its staging, readback and material buffers.
        let material_uploads = previous.as_ref().map_or(0, |a| a.material_uploads);
        let (pipeline, mut reuse, old_read, mask, paper, second_mask) = if let Some(old) = previous {
            drop(old.group);
            drop(old.scalar_group);
            let mut buffers: Vec<_> = old.buffers.into_iter().map(Some).collect();
            for b in &mut buffers[2..=4] {
                *b = None;
            }
            (old.pipeline, buffers, Some(old.read), old.mask, old.paper, old.second_mask)
        } else {
            let module = d.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Brush tile blend"),
                source: wgpu::ShaderSource::Wgsl(include_str!("stamp.wgsl").into()),
            });
            let pipeline = d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("Brush tile blend"),
                layout: None,
                module: &module,
                entry_point: Some("main"),
                compilation_options: Default::default(),
                cache: None,
            });
            (pipeline, Vec::new(), None, None, None, None)
        };
        let make = |size, usage| {
            d.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Brush tile cache"),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let page = PAGE as u64;
        let mut allocate = |index: usize, size, usage| {
            reuse
                .get_mut(index)
                .and_then(Option::take)
                .unwrap_or_else(|| make(size, usage))
        };
        let mut buffers = vec![allocate(0, 208, U::UNIFORM | U::COPY_DST)];
        for n in [
            (32 + 16384) * page,
            slots * TILE,
            slots * TILE,
            ledger_size,
            PAPER_BYTES + 4096 * 4096,
            TILE * page,
            TILE * page / 2,
            4 * SCALAR_PAGE as u64,
        ] {
            buffers.push(allocate(
                buffers.len(),
                n,
                U::STORAGE | U::COPY_SRC | U::COPY_DST,
            ));
        }
        let read = old_read
            .unwrap_or_else(|| make(page * (TILE + TILE / 4 + 4), U::MAP_READ | U::COPY_DST));
        let oom = pollster::block_on(d.pop_error_scope());
        let validation = pollster::block_on(d.pop_error_scope());
        if let Some(e) = oom.or(validation) {
            eprintln!("GPU stamp cache: {e}");
            return None;
        }
        let mut entries: Vec<_> = buffers
            .iter()
            .enumerate()
            .map(|(i, b)| wgpu::BindGroupEntry {
                binding: i as u32,
                resource: b.as_entire_binding(),
            })
            .collect();
        let group = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Brush tile blend"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        // Compact stamps never write RGBA. Bind its 32 MiB output as
        // two scalar planes instead, without growing the staging buffer.
        entries[6].resource = buffers[7].as_entire_binding();
        entries[7].resource = buffers[6].as_entire_binding();
        let scalar_group = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Brush scalar planes"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        Some(Atlas {
            scalar_group,
            pipeline,
            group,
            buffers,
            read,
            versions: vec![[u64::MAX; 3]; slots as usize],
            material_uploads,
            second_mask,
            mask,
            paper,
            side,
            compact: false,
        })
    }

    pub(super) fn prime_material(&self, primary: Option<&Arc<[u8]>>,
        second: Option<&Arc<[u8]>>, paper: Option<&Arc<Vec<f32>>>) {
        let Some(offset) = (4096usize * 4096).checked_sub(second.map_or(0, |v| v.len().next_multiple_of(4))) else { return };
        if primary.is_some_and(|v| v.len() > offset) || paper.is_some_and(|v| v.len() > PAPER_BYTES as usize / 4)
            || self.failed.load(Ordering::Acquire) { return; }
        // Never queue behind a drawing submission or allocate an atlas for
        // an inactive document just because the shared preset changed.
        let Ok(mut cache) = self.stamps.try_lock() else { return };
        if cache.invalid { return; }
        if let Some(atlas) = cache.atlas.as_mut() {
            let previous = atlas.material_uploads;
            self.write_material(atlas, primary, second, paper, offset);
            if atlas.material_uploads != previous {
                self.queue.submit([]);
            }
        }
    }

    fn write_material(&self, atlas: &mut Atlas, primary: Option<&Arc<[u8]>>,
        second: Option<&Arc<[u8]>>, paper: Option<&Arc<Vec<f32>>>, second_offset: usize) {
        let mask_len = primary.map_or(0, |v| v.len());
        let b = &atlas.buffers;
        // Share the paper binding to stay within eight storage buffers.
        // Keep the exact immutable allocations alive. Unlike raw addresses,
        // Arc identity cannot alias a later brush after a preset is replaced.
        let upload = |offset: u64, bytes: &[u8]| {
            let aligned = bytes.len() & !3;
            if aligned != 0 {
                self.queue.write_buffer(&b[5], offset, &bytes[..aligned]);
            }
            if aligned != bytes.len() {
                let mut tail = [0; 4];
                tail[..bytes.len()-aligned].copy_from_slice(&bytes[aligned..]);
                self.queue.write_buffer(&b[5], offset + aligned as u64, &tail);
            }
        };
        if let Some(mask) = primary.filter(|m| !atlas.mask.as_ref().is_some_and(|v| Arc::ptr_eq(v, m))) {
            if mask_len + atlas.second_mask.as_ref().map_or(0, |v| v.len().next_multiple_of(4)) > 4096 * 4096 {
                atlas.second_mask = None;
            }
            upload(PAPER_BYTES, mask);
            atlas.material_uploads += 1;
            atlas.mask = Some(mask.clone());
        }
        if let Some(mask) = second.filter(|m| !atlas.second_mask.as_ref().is_some_and(|v| Arc::ptr_eq(v, m))) {
            if atlas.mask.as_ref().is_some_and(|v| v.len() > second_offset) {
                atlas.mask = None;
            }
            upload(PAPER_BYTES + second_offset as u64, mask);
            atlas.material_uploads += 1;
            atlas.second_mask = Some(mask.clone());
        }
        if let Some(paper) = paper.filter(|m| !atlas.paper.as_ref().is_some_and(|v| Arc::ptr_eq(v, m))) {
            self.queue.write_buffer(&b[5], 0, bytemuck::cast_slice(paper));
            atlas.material_uploads += 1;
            atlas.paper = Some(paper.clone());
        }
    }

    pub(super) fn run_stamp(
        &self,
        s: &Stamp<'_>,
        tiles: &[StampTile],
        fetch: &dyn Fn(usize, usize) -> Option<Vec<Rgba>>,
        owner: Option<&Arc<Gpu>>,
    ) -> Option<Vec<StampResult>> {
        let second = s.paired.and_then(|p| p.mask);
        let second_len = second.map_or(0, |v| v.len());
        let mask_len = s.mask.map_or(0, |v| v.len());
        let paper_len = s.paper.map_or(0, |v| v.len());
        let second_offset = 4096usize
            .checked_mul(4096)?
            .checked_sub(second_len.next_multiple_of(4))?;
        if mask_len > second_offset
            || s.paired.is_some_and(|p| {
                s.smudge.is_none()
                    || second_len as u64 != u64::from(p.image[0]) * u64::from(p.image[1])
            })
        {
            return None;
        }
        let mut cache = self.stamps.lock().ok()?;
        if cache.invalid
            || self.failed.load(Ordering::Acquire)
            || tiles.is_empty()
            || tiles.len() > SCALAR_PAGE
            || (tiles.len() > PAGE && (!s.compact || !s.selection.is_empty() || s.darken.is_some()))
            || mask_len > 4096 * 4096
            || mask_len as u64 != u64::from(s.image[0]) * u64::from(s.image[1])
            || (s.image[0] != 0 && s.image[1] == 0)
            || paper_len as u64 > PAPER_BYTES / 4
            || (s.period[0] != 0 && s.period[1] == 0)
            || paper_len as u64 != u64::from(s.period[0]) * u64::from(s.period[1])
        {
            return None;
        }
        cache.warm_lease.take();
        // A 5000px image stamp spans up to 80 tiles per axis. Avoid
        // evicting its own leading rows before the next overlapping dab.
        let span =
            (s.bounds[2].saturating_sub(s.bounds[0])).max(s.bounds[3].saturating_sub(s.bounds[1]));
        if !cache.tried_large && s.compact && span > 63 * 64 {
            cache.tried_large = true;
            if self.device.limits().max_storage_buffer_binding_size >= 200 * 1024 * 1024 {
                let previous = cache.atlas.take();
                cache.atlas = self.atlas(40, previous);
            }
        }
        if cache.atlas.is_none() {
            cache.atlas = self.atlas(32, None).or_else(|| self.atlas(24, None));
            if cache.atlas.is_none() {
                cache.invalid = true;
                return None;
            }
        }
        let Cache { atlas, scratch, snapshots, smear_sources, pool, .. } = &mut *cache;
        let atlas = atlas.as_mut()?;
        let PageScratch { slots, taken, descriptors, taps, lookup, alpha, pairs } = scratch;
        if atlas.compact != s.compact {
            atlas.compact = s.compact;
            // Compact slots store two scalars in the ledger instead of RGBA.
            let bytes = if s.compact {
                atlas.buffers[4].size() * 2
            } else {
                atlas.buffers[2].size()
            };
            atlas.side = (bytes / TILE).isqrt() as u32;
            atlas
                .versions
                .resize((atlas.side * atlas.side) as usize, [u64::MAX; 3]);
            atlas.versions.fill([u64::MAX; 3]);
        }
        self.write_material(atlas, s.mask, second, s.paper, second_offset);
        let b = &atlas.buffers;
        slots.clear();
        let smear = s.smudge.is_some();
        if smear && (s.cap.is_some() || s.erase) {
            return None;
        }
        taken.clear();
        taken.resize(atlas.versions.len(), false);
        for t in tiles.iter().filter(|_| !smear) {
            let mut slot = ((t.xy[1] % atlas.side) * atlas.side + t.xy[0] % atlas.side) as usize;
            while taken[slot] {
                slot = (slot + 1) % taken.len();
            }
            taken[slot] = true;
            slots.push(slot);
        }
        let mut encoder = self.device.create_command_encoder(&Default::default());
        descriptors.clear();
        let mut reused = 0;
        for (i, (&slot, t)) in slots.iter().zip(tiles).enumerate() {
            descriptors.push([t.xy[0], t.xy[1], slot as u32, 0]);
            let prev = std::mem::replace(&mut atlas.versions[slot], [u64::MAX; 3]);
            if s.compact {
                if s.erase && s.cap.is_some() && t.versions[1] == paint_ops::WHITE_SOURCE {
                    descriptors[i][3] = 4;
                } else if s.erase && s.cap.is_some() && prev[1] != t.versions[1] {
                    let offset = slot as u64 * TILE / 4;
                    if t.versions[1] == 0 {
                        encoder.clear_buffer(&b[3], offset, Some(TILE / 4));
                    } else {
                        let src = fetch(i, 1)?;
                        if src.len() != 4096 {
                            return None;
                        }
                        alpha.clear();
                        alpha.extend(src.iter().map(|v| v[3]));
                        self.queue
                            .write_buffer(&b[3], offset, bytemuck::cast_slice(alpha));
                    }
                }
                if prev[0] == t.versions[0] && (s.cap.is_none() || prev[2] == t.versions[2]) {
                    reused += 1;
                    continue;
                }
                // At the leading edge of an erase stroke the original alpha
                // already uploaded above is also the current alpha.
                if s.erase
                    && s.cap.is_some()
                    && t.versions[0] != 0
                    && t.versions[0] == t.versions[1]
                    && t.versions[2] == 0
                {
                    descriptors[i][3] |= 2;
                    continue;
                }
                let offset = slot as u64 * TILE / 2;
                if t.versions[0] == 0 && (s.cap.is_none() || t.versions[2] == 0) {
                    // Initialize empty compact slots inside the same dispatch.
                    descriptors[i][3] |= 1;
                } else {
                    pairs.clear();
                    pairs.resize(4096, [0.; 2]);
                    for (component, k) in [0, 2].into_iter().enumerate() {
                        if t.versions[k] == 0 || (k == 2 && s.cap.is_none()) {
                            continue;
                        }
                        let src = fetch(i, k)?;
                        if src.len() != 4096 {
                            return None;
                        }
                        for (pair, p) in pairs.iter_mut().zip(src) {
                            pair[component] = p[3];
                        }
                    }
                    self.queue
                        .write_buffer(&b[4], offset, bytemuck::cast_slice(pairs));
                }
                continue;
            }
            for channel in 0..if s.cap.is_some() { 3 } else { 1 } {
                let id = t.versions[channel];
                // Resolve implicit background pixels in the shader. No upload,
                // even when only part of the tile belongs to the white area.
                if !smear && channel < 2 && id == paint_ops::WHITE_SOURCE {
                    descriptors[i][3] |= 8 << channel;
                    continue;
                }
                if prev[channel] == id {
                    if channel == 0 && id != 0 {
                        reused += 1;
                    }
                    continue;
                }
                let size = if channel == 2 { TILE / 4 } else { TILE };
                let offset = slot as u64 * size;
                if id == 0 {
                    encoder.clear_buffer(&b[2 + channel], offset, Some(size));
                } else if channel == 1 && id == t.versions[0] {
                    encoder.copy_buffer_to_buffer(&b[2], offset, &b[3], offset, TILE);
                } else {
                    let v = fetch(i, channel)?;
                    if v.len() != 4096 {
                        return None;
                    }
                    if channel == 2 {
                        alpha.clear();
                        alpha.extend(v.iter().map(|p| p[3]));
                        self.queue
                            .write_buffer(&b[4], offset, bytemuck::cast_slice(alpha));
                    } else {
                        self.queue
                            .write_buffer(&b[2 + channel], offset, bytemuck::cast_slice(&v));
                    }
                }
            }
        }
        if smear {
            if smear_sources.len() > 2 * 256 * SNAPSHOT_TILES {
                smear_sources.retain(|_, (page, _, _)| page.upgrade().is_some_and(|p| p.host.get().is_none()));
            }
            // Cache immutable inputs by tile version in the original plane.
            lookup.clear();
            for (i, v) in atlas.versions.iter().enumerate() {
                if v[1] != u64::MAX && v[1] != 0 {
                    lookup.insert(v[1], i);
                }
            }
            for t in tiles {
                for id in std::iter::once(t.versions[0]).chain(t.taps) {
                    if let Some(&slot) = lookup.get(&id) {
                        taken[slot] = true;
                    }
                }
            }
            let mut free = taken
                .iter()
                .enumerate()
                .filter_map(|(i, &used)| (!used).then_some(i));
            taps.clear();
            for (i, t) in tiles.iter().enumerate() {
                let mut indices = [u32::MAX; 5];
                for (k, id) in std::iter::once(t.versions[0]).chain(t.taps).enumerate() {
                    if id == 0 {
                        continue;
                    }
                    if id == paint_ops::WHITE_SOURCE {
                        indices[k] = u32::MAX - 1;
                        continue;
                    }
                    let slot = if let Some(&slot) = lookup.get(&id) {
                        reused += 1;
                        slot
                    } else {
                        let slot = free.next()?;
                        // Recover an evicted source directly from its immutable
                        // GPU page, even across the first mixed-color dab.
                        {
                            let size = if s.compact { TILE / 4 } else { TILE };
                            if let Some((page, offset, pigment)) = smear_sources.get(&id) {
                                if let Some(page) = page.upgrade().filter(|p| p.tile_bytes <= size) {
                                    let guard = page.device.lock().unwrap_or_else(|e| e.into_inner());
                                    if let Some((_, Some(buffer))) = guard.as_ref() {
                                        let dest = slot as u64 * size;
                                        encoder.copy_buffer_to_buffer(buffer, *offset, &b[3],
                                            dest, page.tile_bytes);
                                        let source = if page.tile_bytes == size {
                                            atlas.versions[slot][1] = id;
                                            slot
                                        } else {
                                            // Pack a scalar and pigment into one full slot.
                                            // This alias is valid for this dispatch only.
                                            self.queue.write_buffer(&b[3], dest + page.tile_bytes,
                                                bytemuck::bytes_of(pigment));
                                            atlas.versions[slot][1] = u64::MAX;
                                            slot | (1 << 31)
                                        };
                                        lookup.insert(id, source);
                                        indices[k] = source as u32;
                                        reused += 1;
                                        continue;
                                    }
                                }
                            }
                        }
                        let data = fetch(i, k)?;
                        if data.len() != 4096 {
                            return None;
                        }
                        if s.compact {
                            alpha.clear();
                            alpha.extend(data.iter().map(|p| p[3]));
                            self.queue.write_buffer(
                                &b[3],
                                slot as u64 * TILE / 4,
                                bytemuck::cast_slice(alpha),
                            );
                        } else {
                            self.queue.write_buffer(
                                &b[3],
                                slot as u64 * TILE,
                                bytemuck::cast_slice(&data),
                            );
                        }
                        lookup.insert(id, slot);
                        atlas.versions[slot][1] = id;
                        slot
                    };
                    indices[k] = slot as u32;
                }
                descriptors.push([t.xy[0], t.xy[1], indices[0], 0]);
                taps.push([indices[1], indices[2], indices[3], indices[4]]);
            }
            descriptors.extend_from_slice(taps);
            if !s.selection.is_empty() {
                if s.selection.len() != tiles.len() {
                    return None;
                }
                for (i, mask) in s.selection.iter().enumerate() {
                    if let Some(mask) = mask {
                        if mask.len() != 4096 {
                            return None;
                        }
                        descriptors[i][3] = descriptors.len() as u32;
                        descriptors.extend_from_slice(bytemuck::cast_slice(mask.as_ref()));
                    }
                }
            }
        }
        let secondary_start = descriptors.len();
        if let Some(fetch_alpha) = s.darken {
            if !s.selection.is_empty() {
                return None;
            }
            descriptors.resize(secondary_start + tiles.len() * 1024, [0; 4]);
            for (i, t) in tiles.iter().enumerate() {
                let start = secondary_start + i * 1024;
                fetch_alpha(t.xy[0], t.xy[1], bytemuck::cast_slice_mut(&mut descriptors[start..start + 1024]));
            }
        }
        let (canvas, shift) = s.smudge.unwrap_or_default();
        let delta = shift.map(|v| v.ceil() as i32);
        let (pressure, opacity) = s.cap.unwrap_or((1., 1.));
        // For an opaque pressure coat over a separate base, the result plane
        // is a deterministic projection of the ledger and fixed paper. Keep
        // both resident but transfer only the lossless raw coverage.
        let initial = if s.erase { paint_ops::WHITE_SOURCE } else { 0 };
        let project = s.compact && s.cap.is_some() && !smear
            && (s.paper.is_none() || (s.period[0]>0 && s.period[1]>0))
            && s.color[3] == 1. && s.tip_burn.is_none()
            && tiles.iter().all(|t| t.versions[1] == initial && (t.versions[0] == initial || t.versions[2] != 0));
        let deferred = owner.is_some() && (project || smear) && s.defer_coverage;
        let n = tiles.len() as u64;
        let mut params = [
            s.bounds[0],
            s.bounds[1],
            s.bounds[2],
            s.bounds[3],
            s.center[0].to_bits(),
            s.center[1].to_bits(),
            s.profile[0].to_bits(),
            s.profile[1].to_bits(),
            s.color[0].to_bits(),
            s.color[1].to_bits(),
            s.color[2].to_bits(),
            s.color[3].to_bits(),
            s.flow.to_bits(),
            pressure.to_bits(),
            opacity.to_bits(),
            u32::from(s.erase)
                + 2 * u32::from(s.cap.is_some())
                + 4 * u32::from(s.compact)
                + 8 * u32::from(smear)
                + 16 * u32::from(s.lock_alpha)
                + 32 * u32::from(s.finger)
                + 64 * u32::from(s.tip_burn.is_some())
                + 128 * u32::from(s.darken.is_some())
                + 256 * u32::from(deferred)
                + 512 * u32::from(deferred && project && tiles.iter().any(|tile|tile.implicit_coat)),
            s.period[0],
            s.period[1],
            n as u32,
            u32::from(s.period[0].is_power_of_two() && s.period[1].is_power_of_two()),
            s.image[0],
            s.image[1],
            s.rotation[0].to_bits(),
            s.rotation[1].to_bits(),
            (PAPER_BYTES / 4) as u32,
            s.paper_depth.to_bits(),
            canvas[0],
            canvas[1],
            delta[0] as u32,
            delta[1] as u32,
            ((shift[0].ceil() - shift[0]) as f32).to_bits(),
            ((shift[1].ceil() - shift[1]) as f32).to_bits(),
            s.white[0],
            s.white[1],
            (s.tip_burn.unwrap_or_default()[0].ceil() as f32).to_bits(),
            (s.tip_burn.unwrap_or_default()[1].ceil() as f32).to_bits(),
            s.tip_burn
                .map_or(0, |p| ((p[0].ceil() - p[0]) as f32).to_bits()),
            s.tip_burn
                .map_or(0, |p| ((p[1].ceil() - p[1]) as f32).to_bits()),
            s.paired.map_or(0, |p| p.mode),
            ((PAPER_BYTES as usize + second_offset) / 4) as u32,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
        ];
        if let Some(p) = s.paired {
            params[40..].copy_from_slice(&[
                p.center[0].to_bits(),
                p.center[1].to_bits(),
                p.profile[0].to_bits(),
                p.profile[1].to_bits(),
                p.rotation[0].to_bits(),
                p.rotation[1].to_bits(),
                p.image[0],
                p.image[1],
                p.flip[0].to_bits(),
                p.flip[1].to_bits(),
                p.flow.to_bits(),
                0,
            ]);
        }
        self.queue
            .write_buffer(&b[0], 0, bytemuck::cast_slice(&params));
        self.queue
            .write_buffer(&b[1], 0, bytemuck::cast_slice(descriptors));
        encoder.clear_buffer(&b[8], 0, Some(n * 4));
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&atlas.pipeline);
            pass.set_bind_group(0, if s.compact { &atlas.scalar_group } else { &atlas.group }, &[]);
            pass.dispatch_workgroups(4, 4, n as u32);
        }
        let mut offset = if s.compact { n * TILE / 4 } else { n * TILE };
        let split = offset as usize;
        if s.compact && s.cap.is_some() && !project {
            offset *= 2;
        }
        let mut pending = Vec::new();
        if let Some(gpu) = owner.filter(|_| deferred) {
            let tile_bytes = if s.compact { TILE / 4 } else { TILE };
            let mut bytes = n * tile_bytes;
            snapshots.retain(|weak| {
                let Some(page) = weak.upgrade() else { return false };
                if matches!(page.host.get(), Some(Ok(()))) { return false; }
                bytes += page.bytes.load(Ordering::Acquire);
                true
            });
            // Retire pages incrementally behind the working set; stale tile
            // versions disappear before the callback copies their CPU shadow.
            // A 2000 px RGBA smear pins up to 33 × 33 source tiles and
            // the matching destination until its last neighborhood read.
            // Allow both generations to coexist before retiring stale pages.
            let keep = if smear && !s.compact { 144 } else { 64 };
            let retire = snapshots.len().saturating_sub(keep);
            if retire!=0 {
                let pages:Vec<_>=snapshots.iter().take(retire).filter_map(Weak::upgrade)
                    .filter(|p| !p.requested.load(Ordering::Acquire))
                    .filter(|p| {
                        if let Some(summary) = &p.summary {
                            summary.pack(p);
                            return false;
                        }
                        true
                    }).collect();
                Snapshot::prefetch(&pages);
            }
            // Sparse transfers retain only the live slots. Charging them as
            // entire 1 MiB pages can stall a fast diagonal sweep unnecessarily.
            if bytes > 224 * SNAPSHOT_BYTES {
                bytes = snapshots.iter().filter_map(Weak::upgrade)
                    .map(|p|p.bytes.load(Ordering::Acquire)).sum::<u64>() + n * tile_bytes;
                while bytes > 224 * SNAPSHOT_BYTES {
                    let Some(weak) = snapshots.front() else { break };
                    if let Some(page) = weak.upgrade() {
                        Snapshot::prefetch(std::slice::from_ref(&page));
                        page.wait().ok()?;
                        bytes = bytes.saturating_sub(page.bytes.load(Ordering::Acquire));
                    }
                    snapshots.pop_front();
                }
            }
            let occupancy = (project && tiles.iter().any(|tile|tile.implicit_coat)).then(|| {
                let flags = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Final alpha occupancy"), size: n * 4,
                    usage: U::COPY_SRC | U::COPY_DST, mapped_at_creation: false,
                });
                encoder.copy_buffer_to_buffer(&b[8], 0, &flags, 0, n*4);
                flags
            });
            for (j, chunk) in tiles.chunks((SNAPSHOT_BYTES / tile_bytes) as usize).enumerate() {
                let size=chunk.len() as u64 * tile_bytes;
                let buffer = pool.take(size).unwrap_or_else(|| self.snapshot_buffer(size));
                encoder.copy_buffer_to_buffer(&b[6],(if project {offset} else {0})+j as u64*SNAPSHOT_BYTES,&buffer,0,size);
                let page=Arc::new(Snapshot{
                    stroke_id: s.stroke_id,
                    wet_slots: None,
                    summary: occupancy.as_ref().filter(|_| chunk.iter().all(|tile|tile.implicit_coat)).map(|flags| summary::Summary::new(flags, (j*SNAPSHOT_TILES*4) as u64)),
                    live:(0..chunk.len()).map(|_|OnceLock::new()).collect(),device:Mutex::new(Some((gpu.clone(),Some(buffer)))),
                    bytes:AtomicU64::new(size), pool:Arc::downgrade(pool), smear, tile_bytes,
                    requested:AtomicBool::new(false),host:OnceLock::new()});
                snapshots.push_back(Arc::downgrade(&page));
                pending.push(page);
            }
            offset=0;
        } else {
            encoder.copy_buffer_to_buffer(&b[6], if project { offset } else { 0 }, &atlas.read, 0, offset);
        }
        if !s.compact && s.cap.is_some() {
            encoder.copy_buffer_to_buffer(&b[7], 0, &atlas.read, offset, n * TILE / 4);
            offset += n * TILE / 4;
        }
        if smear {
            // Finish all neighborhood reads before replacing any source slots.
            // The shader writes complete tiles even when the dab changes nothing.
            // Copy consecutive runs before mapping, without a second submission.
            let size = if s.compact { TILE / 4 } else { TILE };
            let mut first = 0;
            while first < tiles.len() {
                let start = atlas.slot(tiles[first].xy);
                let mut end = first + 1;
                while end < tiles.len() && atlas.slot(tiles[end].xy) == start + (end - first) {
                    end += 1;
                }
                let count = end - first;
                for version in &mut atlas.versions[start..start + count] {
                    version[1] = u64::MAX;
                }
                encoder.copy_buffer_to_buffer(&b[6], first as u64 * size, &b[3],
                    start as u64 * size, count as u64 * size);
                first = end;
            }
        }
        if pending.is_empty() {
            encoder.copy_buffer_to_buffer(&b[8], 0, &atlas.read, offset, n * 4);
        }
        self.queue.submit([encoder.finish()]);
        self.submissions.fetch_add(1, Ordering::Relaxed);
        // A projected page writes all 4096 values for each candidate. Publish
        // conservative versions without waiting for per-tile flags. The document
        // compares final content with its immutable base before committing.
        let out = if !pending.is_empty() {
            let mut out=Vec::with_capacity(tiles.len());
            for page in pending {
                for (index, slot) in page.live.iter().enumerate() {
                    if smear {
                        smear_sources.insert(tiles[out.len()].next[0],
                            (Arc::downgrade(&page), index as u64 * page.tile_bytes, s.color));
                    }
                    let tile=Arc::new(SnapshotTile{index,page:page.clone(),values:OnceLock::new(),planned:AtomicU64::new(0),stripe:Default::default()});
                    let _=slot.set(Arc::downgrade(&tile));
                    out.push(StampResult{
                        pending:Some(paint_ops::PendingCoverage{page:tile,flags:if !s.compact {5} else if smear {1} else {3}}),
                        alpha:None,color:None,coverage:None,
                    });
                }
            }
            out
        } else { self
            .read_mapped(&atlas.read, offset + n * 4, |bytes| {
                let (pixels, tail) = bytes.split_at(split);
                let alpha = bytemuck::cast_slice::<u8, f32>(pixels);
                let pixels = bytemuck::cast_slice::<u8, Rgba>(pixels);
                let flags = bytemuck::cast_slice::<u8, u32>(&bytes[offset as usize..]);
                let coverage = if project { alpha } else { bytemuck::cast_slice::<u8, f32>(tail) };
                let mut out = Vec::with_capacity(tiles.len());
                for (i, &f) in flags.iter().enumerate() {
                    let range = i * 4096..(i + 1) * 4096;
                    out.push(StampResult {
                        pending:None,
                        alpha: (s.compact && f & 1 != 0).then(|| {
                            let raw=&alpha[range.clone()];
                            if !project { return raw.to_vec(); }
                            let Some(paper)=s.paper else {
                                return if s.erase { raw.iter().map(|a| 1.-a*opacity).collect() }
                                    else { raw.iter().map(|a| a*opacity).collect() };
                            };
                            let [w,h]=s.period.map(|v| v as usize);
                            let [x,y]=tiles[i].xy.map(|v| v as usize*64);
                            let mut values=Vec::with_capacity(4096);
                            for (j,row) in raw.chunks_exact(64).enumerate() {
                                let start=(y+j)%h*w;
                                let mut col=x%w;
                                let mut src=row;
                                while !src.is_empty() {
                                    let len=src.len().min(w-col);
                                    let grain=&paper[start+col..start+col+len];
                                    let ink=src[..len].iter().zip(grain).map(|(a,g)|
                                        a*opacity*(1.-s.paper_depth*(1.-g)));
                                    if s.erase { values.extend(ink.map(|v| 1.-v)); }
                                    else { values.extend(ink); }
                                    col=0;
                                    src=&src[len..];
                                }
                            }
                            values
                        }),
                        color: (!s.compact && f & 1 != 0).then(|| pixels[range.clone()].to_vec()),
                        coverage: (s.cap.is_some() && f & 2 != 0).then(|| coverage[range].to_vec()),
                    });
                }
                Ok(out)
            })
            .ok()? };
        if smear {
            // The last writer wins when coordinates wrap around the atlas.
            for (tile, result) in tiles.iter().zip(&out) {
                let slot = atlas.slot(tile.xy);
                atlas.versions[slot][1] = if result.alpha.is_some() || result.color.is_some() || result.pending.is_some() {
                    tile.next[0]
                } else {
                    tile.versions[0]
                };
            }
        }
        for ((slot, t), r) in slots.iter().copied().zip(tiles).zip(&out) {
            atlas.versions[slot] = [
                if r.color.is_some() || r.alpha.is_some() || r.pending.as_ref().is_some_and(|p|p.flags&1!=0) {
                    t.next[0]
                } else {
                    t.versions[0]
                },
                if s.cap.is_some() && (!s.compact || s.erase) {
                    t.versions[1]
                } else {
                    u64::MAX
                },
                if r.coverage.is_some() || r.pending.as_ref().is_some_and(|p|p.flags&2!=0) {
                    t.next[1]
                } else if s.cap.is_some() {
                    t.versions[2]
                } else {
                    u64::MAX
                },
            ];
        }
        cache.batches += 1;
        cache.reused += reused;
        Some(out)
    }
}
