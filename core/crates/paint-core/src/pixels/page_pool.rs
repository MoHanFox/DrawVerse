//! Paging changes storage, never immutable pixel identity.
use crate::{history_storage, Error, Result, Tile};
use paint_storage::{ManagedFile, ScratchSpace};
use std::{
    collections::{BTreeSet, HashMap},
    io::{Read, Seek, SeekFrom, Write},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex, Weak,
    },
};
const BUCKETS: [usize; 8] = [512, 1024, 2048, 4096, 8192, 16384, 32768, 65552];
#[derive(Clone, Copy, Debug, Default)]
pub struct StorageStats {
    pub resident_tiles: usize,
    pub registered_tiles: usize,
    pub scratch_allocated_bytes: u64,
    pub scratch_live_bytes: u64,
    pub page_reads: u64,
    pub page_writes: u64,
}
#[derive(Debug)]
struct Node {
    tile: Weak<Tile>,
    stamp: u64,
    resident: bool,
}
#[derive(Debug, Default)]
struct Cache {
    nodes: HashMap<u64, Node>,
    order: BTreeSet<(u64, u64)>,
    clock: u64,
}
#[derive(Debug, Default)]
struct Disk {
    file: Option<ManagedFile>,
    end: u64,
    live: u64,
    free: [Vec<u64>; 8],
    reads: u64,
    writes: u64,
}
#[derive(Debug)]
pub(crate) struct PagePool {
    storage: Arc<ScratchSpace>,
    limit: usize,
    disk_limit: u64,
    resident: AtomicUsize,
    cache: Mutex<Cache>,
    disk: Mutex<Disk>,
    trim_lock: Mutex<()>,
}
#[derive(Debug)]
pub(crate) struct Page {
    pool: Arc<PagePool>,
    offset: u64,
    bucket: usize,
    length: usize,
    checksum: u64,
}
fn error(e: impl std::fmt::Display) -> Error {
    Error::Storage(e.to_string())
}
impl PagePool {
    #[cfg(test)]
    pub fn new(limit: usize, disk_limit: u64) -> Arc<Self> {
        Self::with_storage(limit, disk_limit, ScratchSpace::system())
    }
    pub fn with_storage(limit: usize, disk_limit: u64, storage: Arc<ScratchSpace>) -> Arc<Self> {
        Arc::new(Self {
            storage,
            limit,
            disk_limit,
            resident: AtomicUsize::new(0),
            cache: Mutex::new(Cache::default()),
            disk: Mutex::new(Disk::default()),
            trim_lock: Mutex::new(()),
        })
    }
    pub fn attach(self: &Arc<Self>, tile: &Arc<Tile>) -> Result<()> {
        let resident = {
            let mut state = tile.state.lock().unwrap_or_else(|e| e.into_inner());
            if state
                .pool
                .upgrade()
                .is_some_and(|old| !Arc::ptr_eq(&old, self))
            {
                return Err(Error::InvalidArgument(
                    "tile already belongs to another document cache",
                ));
            }
            if state
                .pool
                .upgrade()
                .is_some_and(|old| Arc::ptr_eq(&old, self))
                && self
                    .cache
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .nodes
                    .contains_key(&tile.id)
            {
                return Ok(());
            }
            // An owned import clone can retain a cold page from its source.
            // Detach that backing after loading, so this pool's disk quota and
            // lifetime account for all of its pixel storage.
            if state
                .backing
                .as_ref()
                .is_some_and(|page| !Arc::ptr_eq(&page.pool, self))
            {
                if state.resident.is_none() {
                    state.resident = Some(state.backing.as_ref().expect("foreign backing").read()?);
                }
                state.backing = None;
            }
            state.pool = Arc::downgrade(self);
            state.is_resident()
        };
        {
            let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            cache.clock += 1;
            let stamp = cache.clock;
            cache.nodes.insert(
                tile.id,
                Node {
                    tile: Arc::downgrade(tile),
                    stamp,
                    resident,
                },
            );
            if resident {
                cache.order.insert((stamp, tile.id));
                self.resident.fetch_add(1, Ordering::Relaxed);
            }
        }
        self.trim()
    }
    pub fn untrack(&self, id: u64) {
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(node) = cache.nodes.remove(&id) {
            cache.order.remove(&(node.stamp, id));
            if node.resident {
                self.resident.fetch_sub(1, Ordering::Relaxed);
            }
        }
    }
    pub fn touch(self: &Arc<Self>, id: u64, loaded: bool) -> Result<()> {
        if !loaded && self.resident.load(Ordering::Relaxed) < self.limit {
            return Ok(());
        }
        {
            let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            cache.clock += 1;
            let stamp = cache.clock;
            let Some(node) = cache.nodes.get_mut(&id) else {
                return Ok(());
            };
            let old = node.stamp;
            let was = node.resident;
            node.stamp = stamp;
            if !was && loaded {
                node.resident = true;
                self.resident.fetch_add(1, Ordering::Relaxed);
            }
            let now = node.resident;
            cache.order.remove(&(old, id));
            if now {
                cache.order.insert((stamp, id));
            }
        }
        if loaded {
            self.trim()?;
        }
        Ok(())
    }
    fn cold(&self, id: u64) {
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(node) = cache.nodes.get_mut(&id) {
            let stamp = node.stamp;
            if node.resident {
                node.resident = false;
                self.resident.fetch_sub(1, Ordering::Relaxed);
            }
            cache.order.remove(&(stamp, id));
        }
    }
    pub fn discard_loaded(&self, tile: &Tile, pixels: &Arc<Box<[crate::Pixel]>>) {
        let mut state = tile.state.lock().unwrap_or_else(|e| e.into_inner());
        if state
            .resident
            .as_ref()
            .is_some_and(|value| Arc::ptr_eq(value, pixels))
        {
            state.resident = None;
            self.cold(tile.id);
        }
    }
    pub fn trim(self: &Arc<Self>) -> Result<()> {
        if self.resident.load(Ordering::Relaxed) <= self.limit {
            return Ok(());
        }
        let _guard = self.trim_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut attempts = self.resident.load(Ordering::Relaxed);
        while self.resident.load(Ordering::Relaxed) > self.limit && attempts > 0 {
            attempts -= 1;
            let (id, tile) = {
                let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
                let Some((_, id)) = cache.order.first().copied() else {
                    break;
                };
                cache.clock += 1;
                let stamp = cache.clock;
                let node = cache.nodes.get_mut(&id).expect("LRU node");
                let old = node.stamp;
                node.stamp = stamp;
                let tile = node.tile.upgrade();
                cache.order.remove(&(old, id));
                cache.order.insert((stamp, id));
                (id, tile)
            };
            let Some(tile) = tile else {
                self.untrack(id);
                continue;
            };
            {
                let mut state = tile.state.lock().unwrap_or_else(|e| e.into_inner());
                if state.resident.is_none() {
                    state.resolve()?;
                    state.expand();
                }
                match &state.resident {
                    Some(pixels) if Arc::strong_count(pixels) == 1 => {
                        if state.backing.is_none() {
                            state.backing = Some(self.write(pixels)?);
                        }
                        state.compact = None;
                        state.resident = None;
                        // Tile state -> registry is the only nested lock order.
                        // Publish eviction before unlocking state, so a concurrent
                        // reload cannot lose its residency registration.
                        self.cold(id);
                    }
                    None => {
                        self.cold(id);
                    }
                    _ => {}
                }
            };
            drop(tile);
        }
        Ok(())
    }
    fn write(self: &Arc<Self>, pixels: &[crate::Pixel]) -> Result<Arc<Page>> {
        #[cfg(test)]
        if FAIL_WRITES.with(|value| value.get()) {
            return Err(error("injected scratch write failure"));
        }
        let mut bytes = Vec::new();
        history_storage::encode_pixels(&mut bytes, pixels).map_err(error)?;
        let bucket = BUCKETS
            .iter()
            .position(|size| *size >= bytes.len())
            .ok_or_else(|| error("invalid page length"))?;
        let mut disk = self.disk.lock().unwrap_or_else(|e| e.into_inner());
        let recycled = disk.free[bucket].pop();
        let offset = match recycled {
            Some(offset) => offset,
            None => {
                if disk.end.saturating_add(BUCKETS[bucket] as u64) > self.disk_limit {
                    return Err(error("document scratch capacity exhausted"));
                }
                disk.end
            }
        };
        let result = (|| -> std::io::Result<()> {
            if disk.file.is_none() {
                disk.file = Some(self.storage.tempfile("pages")?);
            }
            let file = disk.file.as_mut().expect("scratch opened");
            file.seek(SeekFrom::Start(offset))?;
            file.write_all(&bytes)?;
            Ok(())
        })();
        if let Err(e) = result {
            if recycled.is_some() {
                disk.free[bucket].push(offset);
            }
            return Err(error(e));
        }
        if recycled.is_none() {
            disk.end += BUCKETS[bucket] as u64;
        }
        disk.live += BUCKETS[bucket] as u64;
        disk.writes += 1;
        Ok(Arc::new(Page {
            pool: Arc::clone(self),
            offset,
            bucket,
            length: bytes.len(),
            checksum: history_storage::hash(history_storage::HASH_START, &bytes),
        }))
    }
    pub fn storage(&self) -> Arc<ScratchSpace> {
        Arc::clone(&self.storage)
    }
    pub fn stats(&self) -> StorageStats {
        let (resident_tiles, registered_tiles) = {
            let cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            (self.resident.load(Ordering::Relaxed), cache.nodes.len())
        };
        let disk = self.disk.lock().unwrap_or_else(|e| e.into_inner());
        StorageStats {
            resident_tiles,
            registered_tiles,
            scratch_allocated_bytes: disk.end,
            scratch_live_bytes: disk.live,
            page_reads: disk.reads,
            page_writes: disk.writes,
        }
    }
    #[cfg(test)]
    pub(crate) fn corrupt_for_test(&self) {
        let mut disk = self.disk.lock().unwrap();
        disk.file
            .as_mut()
            .unwrap()
            .seek(SeekFrom::Start(0))
            .unwrap();
        disk.file.as_mut().unwrap().write_all(&[255]).unwrap();
    }
}
#[cfg(test)]
thread_local! {static FAIL_WRITES:std::cell::Cell<bool>=const {std::cell::Cell::new(false)};}
#[cfg(test)]
pub(crate) fn fail_writes_for_test(value: bool) {
    FAIL_WRITES.with(|flag| flag.set(value));
}
impl Page {
    fn verified_bytes(&self) -> Result<Vec<u8>> {
        let mut bytes = vec![0; self.length];
        {
            let mut disk = self.pool.disk.lock().unwrap_or_else(|e| e.into_inner());
            let file = disk
                .file
                .as_mut()
                .ok_or_else(|| error("missing document scratch"))?;
            file.seek(SeekFrom::Start(self.offset)).map_err(error)?;
            file.read_exact(&mut bytes).map_err(error)?;
            disk.reads += 1;
        }
        if history_storage::hash(history_storage::HASH_START, &bytes) != self.checksum {
            return Err(error("document scratch checksum mismatch"));
        }
        Ok(bytes)
    }
    pub fn verify(&self) -> Result<()> {
        self.verified_bytes().map(|_| ())
    }
    pub fn read(&self) -> Result<Arc<Box<[crate::Pixel]>>> {
        let bytes = self.verified_bytes()?;
        Ok(Arc::new(
            history_storage::decode_page(&bytes)
                .map_err(error)?
                .into_boxed_slice(),
        ))
    }
}
impl Drop for Page {
    fn drop(&mut self) {
        let mut disk = self.pool.disk.lock().unwrap_or_else(|e| e.into_inner());
        disk.live -= BUCKETS[self.bucket] as u64;
        disk.free[self.bucket].push(self.offset);
    }
}

#[cfg(test)]
#[path = "tests/page_pool_tests.rs"]
mod tests;
