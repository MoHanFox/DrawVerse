use crate::{
    page_pool::{Page, PagePool},
    Pixel, Result,
};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc, Mutex, Weak,
};
pub const TILE_SIZE: u32 = 64;
pub const TILE_BYTES: usize = TILE_SIZE as usize * TILE_SIZE as usize * 16;
static NEXT_TILE: AtomicU64 = AtomicU64::new(1);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TileCoord {
    pub x: u32,
    pub y: u32,
}
impl TileCoord {
    /// Local coordinates use two's complement in Rust only; no C ABI representation.
    pub fn from_signed(x: i32, y: i32) -> Self {
        Self {
            x: x as u32,
            y: y as u32,
        }
    }
    pub fn signed_x(self) -> i32 {
        self.x as i32
    }
    pub fn signed_y(self) -> i32 {
        self.y as i32
    }
}
#[derive(Debug)]
pub(crate) struct State {
    // One flat background, never another Tile. Changing ink collapses the coat.
    coat: Option<(Pixel, Arc<Vec<f32>>, Arc<Box<[Pixel]>>)>,
    // Separate Arc header from the boxed pixel allocation: Vec -> Arc<[Pixel]>
    // would allocate and copy an entire tile again on every brush dab.
    pub resident: Option<Arc<Box<[Pixel]>>>,
    pub compact: Option<(Pixel, Arc<Vec<f32>>, bool)>,
    pub backing: Option<Arc<Page>>,
    pub pool: Weak<PagePool>,
}
/// Pixels are immutable. Paging only changes storage representation.
#[derive(Debug)]
pub struct Tile {
    // Bounded reconstruction log for the display atlas. Never holds old tiles.
    replay: Vec<DisplayDab>,
    pub(crate) id: u64,
    pub(crate) state: Mutex<State>,
    empty: bool,
    ink: Option<Pixel>,
    solid: std::sync::OnceLock<Option<Pixel>>,
    white: std::sync::OnceLock<bool>,
}
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct DisplayDab {
    pub parent: u64,
    pub shape: [f32; 4],
    pub ink: [f32; 4],
    pub bounds: [f32; 4],
}
#[inline]
fn ink_pixel(ink: Pixel, amount: f32, on_white: bool) -> Pixel {
    let pixel = ink.scaled(amount);
    if on_white { pixel.over(Pixel::WHITE) } else { pixel }
}
impl State {
    pub(crate) fn is_resident(&self) -> bool {
        self.resident.is_some() || self.compact.is_some() || self.coat.is_some()
    }
    pub(crate) fn expand(&mut self) {
        if let Some((ink, amounts, base)) = self.coat.take() {
            let pixels = base.iter().zip(amounts.iter())
                .map(|(&dst, &a)| ink.scaled(a).over(dst))
                .collect::<Vec<_>>();
            self.resident = Some(Arc::new(pixels.into_boxed_slice()));
        }
        if let Some((ink, amounts, on_white)) = self.compact.take() {
            self.resident = Some(Arc::new(
                amounts
                    .iter()
                    .map(|&a| ink_pixel(ink, a, on_white))
                    .collect::<Vec<_>>()
                    .into_boxed_slice(),
            ));
        }
    }
}
impl Clone for Tile {
    fn clone(&self) -> Self {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        Self {
            replay: self.replay.clone(),
            id: NEXT_TILE.fetch_add(1, Ordering::Relaxed),
            state: Mutex::new(State {
                // Owned staging copies must not permanently pin another
                // cache's resident buffer. Snapshot sharing uses Arc<Tile>.
                resident: state
                    .resident
                    .as_ref()
                    .map(|pixels| Arc::new(pixels.as_ref().clone())),
                compact: state.compact.clone(),
                coat: state.coat.clone(),
                backing: state.backing.clone(),
                pool: Weak::new(),
            }),
            empty: self.empty,
            ink: self.ink,
            solid: self.solid.clone(),
            white: self.white.clone(),
        }
    }
}
impl PartialEq for Tile {
    fn eq(&self, other: &Self) -> bool {
        self.pixels().as_ref() == other.pixels().as_ref()
    }
}
impl Default for Tile {
    fn default() -> Self {
        Self::from_pixels(vec![Pixel::TRANSPARENT; 4096]).expect("fixed tile size")
    }
}
impl Tile {
    pub fn display_dabs(&self) -> &[DisplayDab] {
        &self.replay
    }
    pub fn display_version(&self) -> u64 {
        self.id
    }
    pub(crate) fn record_display_dab(&mut self, old: Option<&Arc<Tile>>, dab: DisplayDab) {
        let previous = old.map_or(&[][..], |t| t.display_dabs());
        // A new source-over stroke can continue a pressure tile, but cannot
        // replay its pressure commands with the source-over blend pipeline.
        let previous = if previous.last().is_some_and(|d| (d.ink[3] < 0.) != (dab.ink[3] < 0.)) {
            &[][..]
        } else { previous };
        let mut log = Vec::with_capacity((previous.len() + 1).min(64));
        log.extend_from_slice(&previous[previous.len().saturating_sub(63)..]);
        log.push(dab);
        self.replay = log;
    }
    pub(crate) fn belongs_to(&self, pool: &Arc<PagePool>) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .pool
            .upgrade()
            .is_some_and(|owner| Arc::ptr_eq(&owner, pool))
    }
    pub(crate) fn can_edit_private(tile: &Arc<Self>) -> bool {
        if Arc::strong_count(tile) != 1 {
            return false;
        }
        let state = tile.state.lock().unwrap_or_else(|e| e.into_inner());
        // One owner plus this dab's read pin. Shared snapshots or cold backing
        // use the immutable copy path instead.
        state.backing.is_none()
            && state
                .resident
                .as_ref()
                .is_some_and(|pixels| Arc::strong_count(pixels) == 2)
    }
    pub(crate) fn edit_private(
        tile: &mut Arc<Self>,
        pool: &Arc<PagePool>,
        updates: &[(usize, Pixel)],
    ) -> Result<()> {
        let old = Arc::downgrade(tile);
        pool.untrack(tile.id);
        // make_mut invalidates renderer/cache Weak identities before changing
        // pixels. If an eviction worker acquired an owner meanwhile, clone.
        let unique = Arc::make_mut(tile);
        let state = unique.state.get_mut().unwrap_or_else(|e| e.into_inner());
        state.pool = Weak::new();
        if state.resident.is_none() {
            state.resident = Some(
                state
                    .backing
                    .as_ref()
                    .ok_or_else(|| crate::Error::Storage("missing private tile backing".into()))?
                    .read()?,
            );
        }
        state.compact = None;
        state.coat = None;
        let pixels = Arc::make_mut(state.resident.as_mut().expect("private pixels loaded"));
        for (offset, pixel) in updates {
            pixels[*offset] = *pixel;
        }
        // Private edits keep the allocation but invalidate device mirrors.
        unique.ink = None;
        unique.replay.clear();
        unique.solid.take();
        unique.white.take();
        unique.id = NEXT_TILE.fetch_add(1, Ordering::Relaxed);
        unique.empty = pixels.iter().all(|pixel| pixel.alpha() == 0.);
        state.backing = None;
        // A Weak reader/eviction worker may have acquired the original after
        // can_edit_private. Keep that immutable version inside the page budget.
        if let Some(original) = old.upgrade() {
            pool.attach(&original)?;
        }
        pool.attach(tile)
    }
    pub(crate) fn compact(id: u64, ink: Pixel, amounts: Vec<f32>) -> Self {
        Self::ink_tile(id, ink, amounts, false)
    }
    pub(crate) fn ink_tile(id: u64, ink: Pixel, amounts: Vec<f32>, on_white: bool) -> Self {
        let empty = !on_white && amounts.iter().all(|&a| a == 0.);
        Self {
            replay: Vec::new(),
            id,
            empty,
            ink: (!on_white).then_some(ink),
            solid: Default::default(),
            white: Default::default(),
            state: Mutex::new(State {
                resident: None,
                backing: None,
                compact: Some((ink, Arc::new(amounts), on_white)),
                coat: None,
                pool: Weak::new(),
            }),
        }
    }
    /// Immutable scalar plane for reduced-resolution display during a stroke.
    pub fn ink_plane(&self) -> Option<(Pixel, Arc<Vec<f32>>, bool)> {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).compact.clone()
    }
    pub(crate) fn coated(id: u64, ink: Pixel, amounts: Vec<f32>, base: Arc<Box<[Pixel]>>) -> Self {
        let mut tile = Self::ink_tile(id, ink, amounts, false);
        let state = tile.state.get_mut().unwrap_or_else(|e| e.into_inner());
        let (_, values, _) = state.compact.take().unwrap();
        tile.empty = tile.empty && base.iter().all(|p| p.alpha() == 0.);
        tile.ink = None;
        state.coat = Some((ink, values, base));
        tile
    }
    pub(crate) fn coat_for(&self, color: Pixel) -> Option<(Arc<Vec<f32>>, Arc<Box<[Pixel]>>)> {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let (ink, values, base) = state.coat.as_ref()?;
        (*ink == color).then(|| (values.clone(), base.clone()))
    }
    pub(crate) fn white_coat(&self, color: Pixel) -> Option<Arc<Vec<f32>>> {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        match &state.compact {
            Some((ink, values, true)) if *ink == color => Some(values.clone()),
            _ => None,
        }
    }
    pub(crate) fn compact_ink(&self) -> Option<Pixel> {
        self.ink
    }
    // Only inspect resident data. A cold tile must not be faulted in
    // solely to decide whether a transport operation is a no-op.
    pub(crate) fn solid_color(&self) -> Option<Pixel> {
        if self.empty {
            return Some(Pixel::TRANSPARENT);
        }
        *self.solid.get_or_init(|| {
            let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((ink, alpha, on_white)) = &state.compact {
                return alpha
                    .iter()
                    .all(|&v| v == alpha[0])
                    .then(|| ink_pixel(*ink, alpha[0], *on_white));
            }
            let p = state.resident.as_ref()?;
            (p[0] == p[4095] && p.iter().all(|&v| v == p[0])).then_some(p[0])
        })
    }
    pub(crate) fn white_ink(&self) -> bool {
        if let Some(ink) = self.ink {
            return ink == Pixel::WHITE;
        }
        *self.white.get_or_init(|| {
            if let Some(solid) = self.solid_color() {
                return solid.components() == [solid.alpha(); 4];
            }
            let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            state
                .resident
                .as_ref()
                .is_some_and(|p| p.iter().all(|v| v.components() == [v.alpha(); 4]))
        })
    }
    pub(crate) fn reserve_id() -> u64 {
        NEXT_TILE.fetch_add(1, Ordering::Relaxed)
    }
    pub fn from_pixels(pixels: Vec<Pixel>) -> Result<Self> {
        Self::with_id(pixels, Self::reserve_id())
    }
    pub(crate) fn with_id(pixels: Vec<Pixel>, id: u64) -> Result<Self> {
        if pixels.len() != 4096 {
            return Err(crate::Error::InvalidArgument(
                "a tile requires exactly 4096 pixels",
            ));
        }
        let empty = pixels.iter().all(|p| p.alpha() == 0.);
        Ok(Self {
            replay: Vec::new(),
            id,
            state: Mutex::new(State {
                resident: Some(Arc::new(pixels.into_boxed_slice())),
                compact: None,
                coat: None,
                backing: None,
                pool: Weak::new(),
            }),
            empty,
            ink: None,
            solid: Default::default(),
            white: Default::default(),
        })
    }
    /// Validate immutable backing without making history travel populate or
    /// churn the pixel LRU. Pages were encoded from validated pixels; their
    /// checksum covers every encoded byte, including values and run lengths.
    pub(crate) fn verify_storage(&self) -> Result<()> {
        let backing = {
            let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if state.is_resident() {
                return Ok(());
            }
            state
                .backing
                .clone()
                .ok_or_else(|| crate::Error::Storage("tile has no backing".into()))?
        };
        backing.verify()
    }
    /// Pin once per tile batch. Never replace an IO failure with transparent data.
    pub fn try_pixels(&self) -> Result<Arc<Box<[Pixel]>>> {
        let (resident, backing, pool) = {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            // Display snapshots must not discard the ink plane needed by
            // the next dab. Eviction still releases both representations.
            if state.resident.is_none() {
                let coat = state.compact.as_ref().filter(|c| c.2).cloned();
                state.expand();
                state.compact = coat;
            }
            (
                state.resident.clone(),
                state.backing.clone(),
                state.pool.upgrade(),
            )
        };
        if let Some(pixels) = resident {
            if let Some(pool) = pool {
                pool.touch(self.id, false)?;
            }
            return Ok(pixels);
        }
        let pixels = backing
            .ok_or_else(|| crate::Error::Storage("tile has no backing".into()))?
            .read()?;
        let pixels = {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            Arc::clone(state.resident.get_or_insert(pixels))
        };
        if let Some(pool) = pool {
            if let Err(error) = pool.touch(self.id, true) {
                // Failed eviction must not turn repeated failed reads into an
                // ever-growing resident cache. The verified backing remains.
                pool.discard_loaded(self, &pixels);
                return Err(error);
            }
        }
        Ok(pixels)
    }
    /// Convenience for tests/reference sampling. Production IO uses try_pixels.
    pub fn pixels(&self) -> Arc<Box<[Pixel]>> {
        self.try_pixels()
            .expect("tile read failed; use try_pixels to handle storage errors")
    }
    pub fn try_pixel(&self, x: u32, y: u32) -> Result<Pixel> {
        if x >= 64 || y >= 64 {
            return Ok(Pixel::TRANSPARENT);
        }
        let mut result = [Pixel::TRANSPARENT];
        self.copy_span((y * 64 + x) as usize, &mut result)?;
        Ok(result[0])
    }
    pub(crate) fn copy_span(&self, start: usize, output: &mut [Pixel]) -> Result<()> {
        let end = start + output.len();
        {
            let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((ink, values, base)) = &state.coat {
                for ((p, &a), &dst) in output.iter_mut().zip(&values[start..end]).zip(&base[start..end]) {
                    *p = ink.scaled(a).over(dst);
                }
                return Ok(());
            }
            if let Some((ink, values, on_white)) = &state.compact {
                for (p, &a) in output.iter_mut().zip(&values[start..end]) {
                    *p = ink_pixel(*ink, a, *on_white);
                }
                return Ok(());
            }
            if let Some(pixels) = &state.resident {
                output.copy_from_slice(&pixels[start..end]);
                return Ok(());
            }
        }
        output.copy_from_slice(&self.try_pixels()?[start..end]);
        Ok(())
    }
    pub fn pixel(&self, x: u32, y: u32) -> Pixel {
        self.try_pixel(x, y)
            .expect("tile read failed; use try_pixel to handle storage errors")
    }
    pub(crate) fn is_empty(&self) -> bool {
        self.empty
    }
}
impl Drop for Tile {
    fn drop(&mut self) {
        if let Some(pool) = self
            .state
            .get_mut()
            .unwrap_or_else(|e| e.into_inner())
            .pool
            .upgrade()
        {
            pool.untrack(self.id);
        }
    }
}
