//! Compact inactive coverage pages on the device and read only the exact
//! per-tile occupancy at commit. CPU readers fault a bounded group on demand.
use super::*;

#[derive(Debug)]
struct Cohort {
    pages: Vec<Weak<Snapshot>>,
    isolated_read: Arc<AtomicBool>,
    next: OnceLock<Weak<Cohort>>,
    stripe: [OnceLock<Result<(), String>>;2],
}

#[derive(Debug)]
pub(super) struct Summary {
    flags: Mutex<Option<wgpu::Buffer>>,
    offset: u64,
    changed: OnceLock<[u64; 3]>,
    // Original tile index to compact device slot. Only live slots can be read.
    packed: OnceLock<[u8; SNAPSHOT_TILES]>,
    cohort: OnceLock<Arc<Cohort>>,
}

impl Summary {
    pub(super) fn new(flags: &wgpu::Buffer, offset: u64) -> Self {
        Self {
            flags: Mutex::new(Some(flags.clone())),
            offset,
            changed: OnceLock::new(),
            packed: OnceLock::new(),
            cohort: OnceLock::new(),
        }
    }
    pub(super) fn slot(&self, i: usize) -> usize {
        self.packed.get().map_or(i, |slots| slots[i] as usize)
    }
    pub(super) fn changed(&self, i: usize) -> Option<bool> {
        self.flag(i, 0)
    }
    pub(super) fn flag(&self, i: usize, plane: usize) -> Option<bool> {
        self.changed.get().map(|bits| bits[plane] & (1u64 << i) != 0)
    }
    // Gather only requested rows, keeping one nearby stripe for unplanned probes.
    // Reads outside the cache promote to a regular full-page fault.
    pub(super) fn read_stripe(&self, start:usize, len:usize, index:usize) -> Result<(),String> {
        const PIXELS:usize = 4*64;
        let Some(group)=self.cohort.get() else {return Ok(())};
        let base=start/PIXELS*PIXELS;
        let stripe=15u64<<(base/64);
        if start+len>base+PIXELS {return Ok(());}
        group.stripe[index].get_or_init(|| {
            let mut copies=Vec::new();
            let mut gpu=None;
            for page in group.pages.iter().filter_map(Weak::upgrade) {
                if page.wet_slots.is_none() || page.requested.load(Ordering::Acquire) {continue;}
                let guard=page.device.lock().unwrap_or_else(|e|e.into_inner());
                let Some((owner,Some(buffer)))=guard.as_ref() else {continue};
                gpu.get_or_insert_with(||owner.clone());
                for (logical,slot) in page.live.iter().enumerate() {
                    let Some(tile)=slot.get().and_then(Weak::upgrade) else {continue};
                    let offset=page.physical_slot(logical) as u64*TILE;
                    let plan=tile.planned.load(Ordering::Acquire);
                    let mask=if index==0 {plan} else {stripe};
                    if mask==0 || mask.count_ones()>16 {continue;}
                    copies.push((tile,buffer.clone(),offset,mask));
                }
            }
            let Some(gpu)=gpu else {return Ok(())};
            if copies.is_empty(){return Ok(());}
            const ROW:u64=64*16;
            let size=copies.iter().map(|(_,_,_,mask)|u64::from(mask.count_ones())*ROW).sum();
            let stage=gpu.device.create_buffer(&wgpu::BufferDescriptor{
                label:Some("Sparse RGBA rows"),size,usage:U::COPY_DST|U::MAP_READ,mapped_at_creation:false,
            });
            let mut encoder=gpu.device.create_command_encoder(&Default::default());
            let mut dst=0;
            for (_,buffer,offset,mask) in &copies {
                let mut rows=*mask;
                while rows!=0 {
                    let first=rows.trailing_zeros();
                    let run=(rows>>first).trailing_ones();
                    let bytes=u64::from(run)*ROW;
                    encoder.copy_buffer_to_buffer(buffer,*offset+u64::from(first)*ROW,&stage,dst,bytes);
                    rows &= !(((1u64<<run)-1)<<first);
                    dst+=bytes;
                }
            }
            gpu.queue.submit([encoder.finish()]);
            gpu.submissions.fetch_add(1,Ordering::Relaxed);
            gpu.read_mapped(&stage,size,|data|{
                let mut pixels=bytemuck::cast_slice::<u8,Rgba>(data);
                for (tile,_,_,mask) in &copies {
                    let (rows,rest)=pixels.split_at(mask.count_ones() as usize*64);
                    let _=tile.stripe[index].set((*mask,Box::from(rows)));
                    pixels=rest;
                }
                Ok(())
            })
        }).clone()
    }
    pub(super) fn fault(&self) -> bool {
        let Some(group) = self.cohort.get() else {
            return false;
        };
        // Sampling one color should never pull an entire 16 MiB group.
        // A second distinct fault is a strong signal of a bulk CPU reader.
        if !group.isolated_read.swap(true, Ordering::AcqRel) {
            return false;
        }
        let pages: Vec<_> = group.pages.iter().filter_map(Weak::upgrade).collect();
        Snapshot::prefetch(&pages);
        // Queue one neighboring group while the CPU consumes this one.
        // Weak links do not extend the lifetime of history or device resources.
        if let Some(next) = group.next.get().and_then(Weak::upgrade) {
            let pages: Vec<_> = next.pages.iter().filter_map(Weak::upgrade).collect();
            Snapshot::prefetch(&pages);
        }
        true
    }
    // Hold the device lock until submission so a simultaneous read never
    // observes a new offset table paired with the old allocation.
    pub(super) fn pack(&self, page: &Snapshot) {
        if page.wet_slots.is_some() || self.packed.get().is_some() || page.requested.load(Ordering::Acquire) {
            return;
        }
        let mut guard = page.device.lock().unwrap_or_else(|e| e.into_inner());
        if page.requested.load(Ordering::Acquire) {
            return;
        }
        let Some((gpu, Some(buffer))) = guard.as_mut() else {
            return;
        };
        let mut slots = [u8::MAX; SNAPSHOT_TILES];
        let mut count = 0;
        for (i, entry) in page.live.iter().enumerate() {
            if entry.get().is_some_and(|v| v.strong_count() > 0) {
                slots[i] = count;
                count += 1;
            }
        }
        if count == 0 || count as usize == page.live.len() {
            return;
        }
        let size = u64::from(count) * TILE / 4;
        let compact = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Resident sparse coverage"),
            size,
            usage: U::COPY_SRC | U::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let mut i = 0;
        while i < page.live.len() {
            if slots[i] == u8::MAX {
                i += 1;
                continue;
            }
            let first = i;
            while i < page.live.len() && slots[i] != u8::MAX {
                i += 1;
            }
            encoder.copy_buffer_to_buffer(
                buffer,
                first as u64 * TILE / 4,
                &compact,
                u64::from(slots[first]) * TILE / 4,
                (i - first) as u64 * TILE / 4,
            );
        }
        gpu.queue.submit([encoder.finish()]);
        gpu.submissions.fetch_add(1, Ordering::Relaxed);
        let old = std::mem::replace(buffer, compact);
        if let Some(pool) = page.pool.upgrade() {
            pool.recycle(old);
        }
        page.bytes.store(size, Ordering::Release);
        let _ = self.packed.set(slots);
    }
}

pub(super) fn batch_len<T>(pages: &[T], bytes: impl Fn(&T) -> u64) -> usize {
    let mut remaining = SNAPSHOT_BYTES * 16;
    for (i, page) in pages.iter().enumerate() {
        let amount = bytes(page);
        if amount > remaining {
            return i.max(1);
        }
        remaining -= amount;
    }
    pages.len()
}

pub(super) fn commit(gpu: &Gpu, pages: &[Arc<Snapshot>], mut carrier: Option<&wet::Ink>) -> Result<(), String> {
    let candidates: Vec<_> = pages
        .iter()
        .filter_map(|page| {
            let summary = page.summary.as_ref()?;
            (summary.changed.get().is_none() && !page.requested.load(Ordering::Acquire))
                .then_some((page, summary))
        })
        .collect();
    for batch in candidates.chunks(4096) {
        // Read retained pigment in the same submission as the first occupancy batch.
        // No candidate pages means resolve_device will read the carrier separately.
        let ink = carrier.take();
        let prefix = ink.map_or(0, |i| i.carry.size());
        let size = prefix + batch.iter().map(|(page, _)| page.live.len() as u64 * 4).sum::<u64>();
        let stage = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Stroke occupancy"),
            size,
            usage: U::MAP_READ | U::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        if let Some(i) = ink { encoder.copy_buffer_to_buffer(&i.carry,0,&stage,0,prefix); }
        let mut offset = prefix;
        for (page, s) in batch {
            let len = page.live.len() as u64 * 4;
            let flags = s.flags.lock().unwrap_or_else(|e| e.into_inner());
            encoder.copy_buffer_to_buffer(
                flags.as_ref().ok_or("missing occupancy buffer")?,
                s.offset,
                &stage,
                offset,
                len,
            );
            offset += len;
        }
        gpu.queue.submit([encoder.finish()]);
        gpu.submissions.fetch_add(1, Ordering::Relaxed);
        gpu.read_mapped(&stage, size, |data| {
            let (saved, occupancy) = data.split_at(prefix as usize);
            if let Some(i) = ink { let _ = i.retained.set(bytemuck::cast_slice(saved).to_vec()); }
            let mut flags = bytemuck::cast_slice::<u8, u32>(occupancy).iter();
            let mut previous: Option<Arc<Cohort>> = None;
            let isolated_read = Arc::new(AtomicBool::new(false));
            let mut remaining = batch;
            while !remaining.is_empty() {
                let n = batch_len(remaining, |(p, _)| {
                    let bytes = p.bytes.load(Ordering::Acquire);
                    if p.wet_slots.is_some() { bytes } else { 4 * bytes }
                });
                let (group, rest) = remaining.split_at(n);
                remaining = rest;
                let peers = Arc::new(Cohort {
                    pages: group.iter().map(|(page, _)| Arc::downgrade(page)).collect(),
                    isolated_read: isolated_read.clone(),
                    next: OnceLock::new(),
                    stripe: Default::default(),
                });
                if let Some(prev) = previous.replace(peers.clone()) {
                    let _ = prev.next.set(Arc::downgrade(&peers));
                }
                for (page, s) in group {
                    let mut bits = [0u64; 3];
                    for i in 0..page.live.len() {
                        let value = *flags.next().ok_or("short occupancy read")?;
                        if page.wet_slots.is_some() {
                            for (plane, mask) in bits.iter_mut().enumerate() {
                                *mask |= u64::from((value >> plane) & 1) << i;
                            }
                        } else if value != 0 {
                            bits[0] |= 1u64 << i;
                        }
                    }
                    let _ = s.cohort.set(peers.clone());
                    let _ = s.changed.set(bits);
                    // History keeps the bitset, not the dispatch allocation.
                    s.flags.lock().unwrap_or_else(|e| e.into_inner()).take();
                }
            }
            Ok(())
        })?;
    }
    Ok(())
}
