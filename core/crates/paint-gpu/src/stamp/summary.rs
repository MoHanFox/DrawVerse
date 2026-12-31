//! Compact inactive coverage pages on the device and read only the exact
//! per-tile occupancy at commit. CPU readers fault a bounded group on demand.
use super::*;

#[derive(Debug)]
struct Cohort {
    pages: Vec<Weak<Snapshot>>,
    isolated_read: Arc<AtomicBool>,
    next: OnceLock<Weak<Cohort>>,
    preview: Arc<PreviewBatch>,
    probe: OnceLock<Result<(), String>>,
}

#[derive(Debug, Default)]
struct PreviewBatch {
    pages: Vec<Weak<Snapshot>>,
    reader: Mutex<()>,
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
    pub(super) fn read_stripe(&self, start:usize, len:usize, planned:bool) -> Result<(),String> {
        const PIXELS:usize = 4*64;
        let Some(group)=self.cohort.get() else {return Ok(())};
        let base=start/PIXELS*PIXELS;
        let stripe=15u64<<(base/64);
        if start+len>base+PIXELS {return Ok(());}
        let pages = if planned { &group.preview.pages } else { &group.pages };
        let gather = || {
            let mut copies=Vec::new();
            let mut gpu=None;
            for page in pages.iter().filter_map(Weak::upgrade) {
                if page.wet_slots.is_none() || page.requested.load(Ordering::Acquire) {continue;}
                let guard=page.device.lock().unwrap_or_else(|e|e.into_inner());
                let Some((owner,Some(buffer)))=guard.as_ref() else {continue};
                gpu.get_or_insert_with(||owner.clone());
                for (logical,slot) in page.live.iter().enumerate() {
                    let Some(tile)=slot.get().and_then(Weak::upgrade) else {continue};
                    let offset=page.physical_slot(logical) as u64*TILE;
                    let plan=tile.planned.load(Ordering::Acquire);
                    let wanted = if planned { plan } else { stripe };
                    if wanted == 0 || wanted.count_ones() > 16 { continue; }
                    let mask = {
                        let mut rows = tile.stripe.lock().unwrap_or_else(|e| e.into_inner());
                        let mut resident = rows.iter().fold(0u64, |bits, (mask, _)| bits | mask);
                        // Evict cold chunks before computing the delta. If a chunk
                        // overlaps the viewport its needed rows are fetched again.
                        while (resident | wanted).count_ones() > MAX_CACHED_ROWS {
                            let i = rows.iter().position(|(m, _)| m & wanted == 0).unwrap_or(0);
                            resident &= !rows.remove(i).0;
                        }
                        wanted & !resident
                    };
                    if mask == 0 { continue; }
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
                    tile.stripe.lock().unwrap_or_else(|e| e.into_inner()).push((*mask, Box::from(rows)));
                    pixels=rest;
                }
                Ok(())
            })
        };
        // Serialize probes and viewport deltas so cached masks stay disjoint.
        let _reader = group.preview.reader.lock().unwrap_or_else(|e| e.into_inner());
        if planned { gather() } else { group.probe.get_or_init(gather).clone() }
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

pub(super) fn wet_flag_bytes(tiles: usize) -> u64 {
    tiles.div_ceil(8) as u64 * 4
}

fn flag_bytes(page: &Snapshot) -> u64 {
    if page.wet_slots.is_some() { wet_flag_bytes(page.live.len()) } else { page.live.len() as u64 * 4 }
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
        let size = prefix + batch.iter().map(|(page, _)| flag_bytes(page)).sum::<u64>();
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
            let len = flag_bytes(page);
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
        // Build cohorts while the GPU maps occupancy. Publish only on success.
        gpu.read_mapped_overlap(&stage, size, || {
            let mut groups = Vec::new();
            let mut previous: Option<Arc<Cohort>> = None;
            let isolated_read = Arc::new(AtomicBool::new(false));
            let mut remaining = batch;
            let mut preview = Arc::new(PreviewBatch::default());
            let mut preview_left = 0;
            while !remaining.is_empty() {
                // At most 16 of 64 rows per tile. Keep the same staging budget
                // as dense reads while sharing one map across several cohorts.
                if preview_left == 0 {
                    preview_left = batch_len(remaining, |(p, _)| {
                        // Logical slots include tiles discarded by GPU compaction.
                        if p.wet_slots.is_some() { p.bytes.load(Ordering::Acquire) / 4 } else { 0 }
                    });
                    preview = Arc::new(PreviewBatch {
                        pages: remaining[..preview_left].iter()
                            .filter(|(p, _)| p.wet_slots.is_some())
                            .map(|(p, _)| Arc::downgrade(p)).collect(),
                        reader: Mutex::new(()),
                    });
                }
                let n = batch_len(&remaining[..preview_left], |(p, _)| {
                    let bytes = p.bytes.load(Ordering::Acquire);
                    if p.wet_slots.is_some() { bytes } else { 4 * bytes }
                });
                let (group, rest) = remaining.split_at(n);
                preview_left -= n;
                remaining = rest;
                let peers = Arc::new(Cohort {
                    pages: group.iter().map(|(page, _)| Arc::downgrade(page)).collect(),
                    isolated_read: isolated_read.clone(),
                    next: OnceLock::new(),
                    preview: preview.clone(),
                    probe: OnceLock::new(),
                });
                if let Some(prev) = previous.replace(peers.clone()) {
                    let _ = prev.next.set(Arc::downgrade(&peers));
                }
                groups.push((group, peers));
            }
            groups
        }, |data, groups| {
            let (saved, occupancy) = data.split_at(prefix as usize);
            if let Some(i) = ink { let _ = i.retained.set(bytemuck::cast_slice(saved).to_vec()); }
            let mut flags = bytemuck::cast_slice::<u8, u32>(occupancy).iter();
            for (group, peers) in groups {
                for (page, s) in group {
                    let mut bits = [0u64; 3];
                    let mut word = 0u32;
                    for i in 0..page.live.len() {
                        if page.wet_slots.is_none() || i % 8 == 0 {
                            word = *flags.next().ok_or("short occupancy read")?;
                        }
                        let value = word;
                        if page.wet_slots.is_some() {
                            word >>= 4;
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
