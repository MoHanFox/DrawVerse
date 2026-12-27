use super::*;
use paint_ops::{Stamp, StampResult, StampTile};
use wgpu::BufferUsages as U;
const PAPER_BYTES: u64 = 2048 * 2048 * 4;
const PAGE: usize = 512;
const TILE: u64 = 65536;
#[derive(Debug, Default)]
pub(super) struct Cache {
    atlas: Option<Atlas>,
    scratch: PageScratch,
    warm_lease: Option<Arc<()>>,
    invalid: bool,
    tried_large: bool,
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
            });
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
            4 * page,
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
        let entries: Vec<_> = buffers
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
        Some(Atlas {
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
            || tiles.len() > PAGE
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
        let Cache { atlas, scratch, .. } = &mut *cache;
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
                + 128 * u32::from(s.darken.is_some()),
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
            pass.set_bind_group(0, &atlas.group, &[]);
            pass.dispatch_workgroups(4, 4, n as u32);
        }
        let mut offset = if s.compact { n * TILE / 4 } else { n * TILE };
        let split = offset as usize;
        if s.compact && s.cap.is_some() {
            offset *= 2;
        }
        encoder.copy_buffer_to_buffer(&b[if s.compact { 7 } else { 6 }], 0, &atlas.read, 0, offset);
        if !s.compact && s.cap.is_some() {
            encoder.copy_buffer_to_buffer(&b[7], 0, &atlas.read, offset, n * TILE / 4);
            offset += n * TILE / 4;
        }
        encoder.copy_buffer_to_buffer(&b[8], 0, &atlas.read, offset, n * 4);
        self.queue.submit([encoder.finish()]);
        self.submissions.fetch_add(1, Ordering::Relaxed);
        let out = self
            .read_mapped(&atlas.read, offset + n * 4, |bytes| {
                let (pixels, tail) = bytes.split_at(split);
                let alpha = bytemuck::cast_slice::<u8, f32>(pixels);
                let pixels = bytemuck::cast_slice::<u8, Rgba>(pixels);
                let flags = bytemuck::cast_slice::<u8, u32>(&bytes[offset as usize..]);
                let coverage = bytemuck::cast_slice::<u8, f32>(tail);
                let mut out = Vec::with_capacity(tiles.len());
                for (i, &f) in flags.iter().enumerate() {
                    let range = i * 4096..(i + 1) * 4096;
                    out.push(StampResult {
                        alpha: (s.compact && f & 1 != 0).then(|| alpha[range.clone()].to_vec()),
                        color: (!s.compact && f & 1 != 0).then(|| pixels[range.clone()].to_vec()),
                        coverage: (s.cap.is_some() && f & 2 != 0).then(|| coverage[range].to_vec()),
                    });
                }
                Ok(out)
            })
            .ok()?;
        if smear {
            // Keep newly written tile versions on the device for the next dab.
            // The original plane is only replaced after this page has finished.
            let mut copy = self.device.create_command_encoder(&Default::default());
            let size = if s.compact { TILE / 4 } else { TILE };
            let mut dirty = false;
            for (i, (t, r)) in tiles.iter().zip(&out).enumerate() {
                if r.alpha.is_none() && r.color.is_none() {
                    continue;
                }
                let slot = (t.xy[1] % atlas.side) * atlas.side + t.xy[0] % atlas.side;
                copy.copy_buffer_to_buffer(
                    &b[if s.compact { 7 } else { 6 }],
                    i as u64 * size,
                    &b[3],
                    u64::from(slot) * size,
                    size,
                );
                atlas.versions[slot as usize][1] = t.next[0];
                dirty = true;
            }
            if dirty {
                self.queue.submit([copy.finish()]);
            }
        }
        for ((slot, t), r) in slots.iter().copied().zip(tiles).zip(&out) {
            atlas.versions[slot] = [
                if r.color.is_some() || r.alpha.is_some() {
                    t.next[0]
                } else {
                    t.versions[0]
                },
                if s.cap.is_some() && (!s.compact || s.erase) {
                    t.versions[1]
                } else {
                    u64::MAX
                },
                if r.coverage.is_some() {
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
