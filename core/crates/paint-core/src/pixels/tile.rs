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
    pending: Option<DeferredPlane>,
    resolved_empty: bool,
    // One flat background, never another Tile. Changing ink collapses the coat.
    // Some(ink) stores source-over coverage. None stores the surviving
    // fraction of the premultiplied base after erasing.
    coat: Option<(Option<Pixel>, Arc<Vec<f32>>, Arc<Box<[Pixel]>>)>,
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
    // Unique for this tile within one monotonic pressure stroke.
    pub(crate) coat_sequence: u64,
    pub(crate) material: Option<Arc<DisplayMaterial>>,
    pub(crate) id: u64,
    pub(crate) state: Mutex<State>,
    empty: bool,
    check_empty: bool,
    ink: Option<Pixel>,
    solid: std::sync::OnceLock<Option<Pixel>>,
    pigment: std::sync::OnceLock<Option<Pixel>>,
}
// Weak resource links keep old undo tiles from retaining large brush libraries.
#[derive(Debug)]
pub struct DisplayMaterial {
    pub mask: Option<Weak<[u8]>>,
    pub paper: Option<Weak<Vec<f32>>>,
    pub image: [u32; 2],
    pub period: [u32; 2],
    pub depth: f32,
}
impl DisplayMaterial {
    pub fn matches(&self, other: &Self) -> bool {
        self.image == other.image && self.period == other.period && self.depth == other.depth
            && self.mask.as_ref().map(Weak::as_ptr) == other.mask.as_ref().map(Weak::as_ptr)
            && self.paper.as_ref().map(Weak::as_ptr) == other.paper.as_ref().map(Weak::as_ptr)
    }
}
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct DisplayDab {
    pub parent: u64,
    pub shape: [f32; 4],
    pub ink: [f32; 4],
    pub bounds: [f32; 4],
    pub tip: [f32; 4], // half extents and rotation axes
    pub core_radius: f32,
    pub opacity: f32, // Negative for destination-out.
}
#[inline]
fn ink_pixel(ink: Pixel, amount: f32, on_white: bool) -> Pixel {
    let pixel = ink.scaled(amount);
    if on_white { pixel.over(Pixel::WHITE) } else { pixel }
}
#[derive(Debug, Clone)]
struct DeferredPlane {
    source: paint_ops::PendingCoverage,
    projection: Option<Projection>,
}
#[derive(Debug, Clone)]
struct Projection {
    ink: Pixel,
    erase: bool,
    white: bool,
    base: Option<Arc<Box<[Pixel]>>>,
    opacity: f32,
    paper: Option<Arc<Vec<f32>>>,
    period: [u32; 2],
    depth: f32,
    coord: TileCoord,
}
impl Projection {
    fn pixel(&self, i: usize, raw: f32) -> Pixel {
        if raw == 0. {
            return self.base.as_ref().map_or_else(
                || {
                    if self.erase || self.white {
                        Pixel::WHITE
                    } else {
                        Pixel::TRANSPARENT
                    }
                },
                |base| base[i],
            );
        }
        let mut a = raw * self.opacity;
        if let Some(paper) = &self.paper {
            let [w, h] = self.period.map(|n| n as usize);
            let x = (self.coord.x as usize * 64 + i % 64) % w;
            let y = (self.coord.y as usize * 64 + i / 64) % h;
            a *= 1. - self.depth * (1. - paper[y * w + x]);
        }
        if let Some(base) = &self.base {
            if self.erase {
                base[i].scaled(1. - a)
            } else {
                self.ink.scaled(a).over(base[i])
            }
        } else {
            ink_pixel(self.ink, if self.erase { 1. - a } else { a }, self.white)
        }
    }
}
impl State {
    // History and sample probes can inspect a packed color page without
    // allocating another full 64 KiB tile or faulting its neighbors.
    fn pending_color(&self) -> Result<Option<Arc<Vec<f32>>>> {
        let Some(pending) = self.pending.as_ref().filter(|p| p.source.flags & 4 != 0)
            else { return Ok(None) };
        let values = pending.source.page.read().map_err(crate::Error::Storage)?;
        if values.len() != 4096 * 4 {
            return Err(crate::Error::Storage("invalid GPU color page".into()));
        }
        Ok(Some(values))
    }

    pub(crate) fn resolve(&mut self) -> Result<()> {
        let Some(pending) = &self.pending else {
            return Ok(());
        };
        if let Some(raw) = self.pending_color()? {
            let pixels: Box<[Pixel]> = raw.chunks_exact(4)
                .map(|v| Pixel::from_device([v[0], v[1], v[2], v[3]])).collect();
            self.resolved_empty = pixels.iter().all(|p| p.alpha() == 0.);
            self.resident = Some(Arc::new(pixels));
            self.pending = None;
            return Ok(());
        }
        let raw = pending.source.page.read().map_err(crate::Error::Storage)?;
        if raw.len() != 4096 {
            return Err(crate::Error::Storage("invalid GPU coverage page".into()));
        }
        if let Some(p) = &pending.projection {
            if p.paper.is_none() && p.opacity == 1. && !p.erase && p.base.is_none() {
                self.resolved_empty = !p.white && raw.iter().all(|&a| a == 0.);
                self.compact = Some((p.ink, raw, p.white));
                self.pending = None;
                return Ok(());
            }
            let mut a = raw.as_ref().clone();
            if let Some(paper) = &p.paper {
                let [w, h] = p.period.map(|n| n as usize);
                let x = p.coord.x as usize * 64 % w;
                for (j, row) in a.chunks_exact_mut(64).enumerate() {
                    let offset = (p.coord.y as usize * 64 + j) % h * w;
                    let grain = &paper[offset..offset + w];
                    for (value, g) in row
                        .iter_mut()
                        .zip(grain[x..].iter().chain(grain.iter().cycle()))
                    {
                        *value *= p.opacity;
                        *value *= 1. - p.depth * (1. - g);
                    }
                }
            } else {
                for value in &mut a {
                    *value *= p.opacity;
                }
            }
            if p.erase {
                for value in &mut a {
                    *value = 1. - *value;
                }
            }
            if let Some(base) = &p.base {
                self.resolved_empty =
                    p.erase && !base.iter().zip(&a).any(|(v, a)| v.alpha() * a > 0.);
                self.coat = Some(((!p.erase).then_some(p.ink), Arc::new(a), base.clone()));
            } else {
                self.resolved_empty = !p.white && a.iter().all(|v| *v == 0.);
                self.compact = Some((p.ink, Arc::new(a), p.white));
            }
        } else {
            self.compact = Some((Pixel::from_device([0., 0., 0., 1.]), raw, false));
        }
        self.pending = None;
        Ok(())
    }
    pub(crate) fn is_resident(&self) -> bool {
        self.pending.is_some() || self.resident.is_some() || self.compact.is_some() || self.coat.is_some()
    }
    pub(crate) fn expand(&mut self) {
        if let Some((ink, amounts, base)) = self.coat.take() {
            let pixels = base.iter().zip(amounts.iter())
                .map(|(&dst, &a)| ink.map_or_else(|| dst.scaled(a), |color| color.scaled(a).over(dst)))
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
            coat_sequence: 0,
            material: self.material.clone(),
            id: NEXT_TILE.fetch_add(1, Ordering::Relaxed),
            state: Mutex::new(State {
                pending: state.pending.clone(),
                resolved_empty: state.resolved_empty,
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
            check_empty: self.check_empty,
            ink: self.ink,
            solid: self.solid.clone(),
            pigment: self.pigment.clone(),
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
    pub fn display_material(&self) -> Option<&DisplayMaterial> { self.material.as_deref() }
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
        let previous = if previous.last().is_some_and(|d| (d.ink[3] < 0.) != (dab.ink[3] < 0.) || (d.shape[2] < 0.) != (dab.shape[2] < 0.)) {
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
        state.resolved_empty = false;
        unique.check_empty = false;
        unique.ink = None;
        unique.replay.clear();
        unique.material = None;
        unique.coat_sequence = 0;
        unique.solid.take();
        unique.pigment.take();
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
    pub(crate) fn plan_rgba_rows(&self, mask:u64) {
        if !self.check_empty { return; }
        let state=self.state.lock().unwrap_or_else(|e|e.into_inner());
        if let Some(p)=state.pending.as_ref().filter(|p|p.source.flags & 4 != 0) {
            p.source.page.plan_rgba_rows(mask);
        }
    }

    pub(crate) fn pending_rgba(id: u64, source: paint_ops::PendingCoverage) -> Self {
        debug_assert_eq!(source.flags & 5, 5);
        let pending = DeferredPlane { source, projection: None };
        Self::scalar_tile(id, false, None, None, Some(pending))
    }
    pub(crate) fn pending_plane(
        id: u64,
        source: paint_ops::PendingCoverage,
        output: Option<(
            &paint_ops::Stamp<'_>,
            TileCoord,
            Pixel,
            bool,
            Option<Arc<Box<[Pixel]>>>,
        )>,
    ) -> Self {
        let projection = output.map(|(s, coord, ink, white, base)| Projection {
            ink: if s.erase { Pixel::WHITE } else { ink },
            erase: s.erase,
            white,
            base,
            opacity: s.cap.map_or(1., |v| v.1),
            // Smudge stores final alpha, already modulated by the material.
            paper: if s.smudge.is_some() {
                None
            } else {
                s.paper.cloned()
            },
            period: s.period,
            depth: s.paper_depth,
            coord,
        });
        let ink = projection
            .as_ref()
            .and_then(|p| (!p.white && p.base.is_none()).then_some(p.ink));
        let pending = DeferredPlane { source, projection };
        Self::scalar_tile(id, false, ink, None, Some(pending))
    }
    /// Compare candidate tiles against the implicit layer without allocating RGBA.
    pub(crate) fn unchanged_implicit(&self, extent: (u32, u32)) -> Result<bool> {
        if !self.check_empty {
            return Ok(false);
        }
        let white = extent.0 != 0 && extent.1 != 0;
        let target = |i: usize| {
            if (i % 64) < extent.0 as usize && (i / 64) < extent.1 as usize {
                Pixel::WHITE
            } else {
                Pixel::TRANSPARENT
            }
        };
        {
            let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(DeferredPlane { source, projection: None }) = &state.pending {
                if source.flags & 4 != 0 {
                    if let Some(changed) = source.page.changed_from_implicit() {
                        return Ok(!changed);
                    }
                }
            }
            if let Some(DeferredPlane {
                source,
                projection: Some(p),
            }) = &state.pending
            {
                if let Some(changed) = source.page.changed_from_implicit() {
                    return Ok(!changed);
                }
                let raw = source.page.read().map_err(crate::Error::Storage)?;
                if !p.erase && !white {
                    return Ok(!raw.iter().any(|a| *a > 0.));
                }
                return Ok(raw
                    .iter()
                    .enumerate()
                    .all(|(i, v)| p.pixel(i, *v) == target(i)));
            }
            if let Some(raw) = state.pending_color()? {
                if !white { return Ok(raw.chunks_exact(4).all(|v| v[3] == 0.)); }
                return Ok(raw.chunks_exact(4).enumerate().all(|(i, v)| v == target(i).components()));
            }
        }
        Ok(self
            .try_pixels()?
            .iter()
            .enumerate()
            .all(|(i, v)| *v == target(i)))
    }
    pub(crate) fn matches_stroke_base(&self, stroke_id: u64) -> Option<bool> {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let source = &state.pending.as_ref()?.source;
        // Bit 3 means the immutable pre-stroke RGBA plane was bound.
        if source.flags & 8 == 0 { return None; }
        Some(!source.page.changed_from_stroke_base(stroke_id)?)
    }
    pub(crate) fn same_pixels(&self, other: &Arc<Box<[Pixel]>>) -> Result<bool> {
        {
            let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(DeferredPlane {
                source,
                projection: Some(p),
            }) = &state.pending
            {
                let raw = source.page.read().map_err(crate::Error::Storage)?;
                return Ok(other
                    .iter()
                    .enumerate()
                    .all(|(i, v)| p.pixel(i, raw[i]) == *v));
            }
            if let Some(raw) = state.pending_color()? {
                return Ok(raw.chunks_exact(4).zip(other.iter()).all(|(a,b)| a == b.components()));
            }
        }
        Ok(self.try_pixels()?.as_ref() == other.as_ref())
    }
    pub fn pending_base(&self) -> Option<Option<Arc<Box<[Pixel]>>>> {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        Some(state.pending.as_ref()?.projection.as_ref()?.base.clone())
    }
    pub(crate) fn pending_values(&self) -> Option<Arc<Vec<f32>>> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.resolve().ok()?;
        state
            .compact
            .as_ref()
            .map(|v| v.1.clone())
            .or_else(|| state.coat.as_ref().map(|v| v.1.clone()))
    }
    pub(crate) fn compact(id: u64, ink: Pixel, amounts: Vec<f32>) -> Self {
        Self::ink_tile(id, ink, amounts, false)
    }
    pub(crate) fn ink_tile(id: u64, ink: Pixel, amounts: Vec<f32>, on_white: bool) -> Self {
        let empty = !on_white && amounts.iter().all(|&a| a == 0.);
        Self::scalar_tile(
            id,
            empty,
            (!on_white).then_some(ink),
            Some((ink, Arc::new(amounts), on_white)),
            None,
        )
    }
    fn scalar_tile(
        id: u64,
        empty: bool,
        ink: Option<Pixel>,
        compact: Option<(Pixel, Arc<Vec<f32>>, bool)>,
        pending: Option<DeferredPlane>,
    ) -> Self {
        Self {
            replay: Vec::new(),
            coat_sequence: 0,
            material: None,
            id,
            empty,
            check_empty: pending.as_ref().is_some_and(|p| p.projection.is_some() || p.source.flags & 4 != 0),
            ink,
            solid: Default::default(),
            pigment: Default::default(),
            state: Mutex::new(State {
                pending,
                resolved_empty: false,
                resident: None,
                backing: None,
                compact,
                coat: None,
                pool: Weak::new(),
            }),
        }
    }
    /// Immutable scalar plane for reduced-resolution display during a stroke.
    pub fn ink_plane(&self) -> Option<(Pixel, Arc<Vec<f32>>, bool)> {
        let mut state=self.state.lock().unwrap_or_else(|e|e.into_inner());
        state.resolve().ok()?;
        state.compact.clone()
    }
    pub(crate) fn coated(id: u64, ink: Pixel, amounts: Vec<f32>, base: Arc<Box<[Pixel]>>) -> Self {
        let mut tile = Self::ink_tile(id, ink, amounts, false);
        let state = tile.state.get_mut().unwrap_or_else(|e| e.into_inner());
        let (_, values, _) = state.compact.take().unwrap();
        tile.empty = tile.empty && base.iter().all(|p| p.alpha() == 0.);
        tile.ink = None;
        state.coat = Some((Some(ink), values, base));
        tile
    }
    pub(crate) fn erased(id: u64, remaining: Vec<f32>, base: Arc<Box<[Pixel]>>) -> Self {
        let mut tile = Self::ink_tile(id, Pixel::WHITE, remaining, false);
        let state = tile.state.get_mut().unwrap_or_else(|e| e.into_inner());
        let (_, values, _) = state.compact.take().unwrap();
        tile.empty = !base.iter().zip(values.iter()).any(|(p, a)| p.alpha() * a > 0.);
        tile.ink = None;
        state.coat = Some((None, values, base));
        tile
    }
    pub(crate) fn erase_plane(&self) -> Option<(Arc<Vec<f32>>, Arc<Box<[Pixel]>>)> {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let (None, values, base) = state.coat.as_ref()? else { return None };
        Some((values.clone(),base.clone()))
    }
    pub fn display_coat(&self) -> Option<(u64, Option<Pixel>, Arc<Vec<f32>>, Arc<Box<[Pixel]>>)> {
        if self.coat_sequence == 0 { return None; }
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let (ink, amounts, base) = state.coat.as_ref()?;
        Some((self.coat_sequence, *ink, amounts.clone(), base.clone()))
    }
    pub(crate) fn coat_for(&self, color: Pixel) -> Option<(Arc<Vec<f32>>, Arc<Box<[Pixel]>>)> {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let (ink, values, base) = state.coat.as_ref()?;
        (*ink == Some(color)).then(|| (values.clone(), base.clone()))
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
        self.single_ink().is_some_and(|ink| ink == Pixel::WHITE || ink == Pixel::TRANSPARENT)
    }

    // A premultiplied tile can travel as alpha only when its RGB channels
    // are exactly reproducible from one opaque pigment. Never fault in a
    // cold tile for this classification.
    pub(crate) fn single_ink(&self) -> Option<Pixel> {
        if self.empty { return Some(Pixel::TRANSPARENT); }
        if let Some(ink) = self.ink.filter(|ink| ink.alpha() == 1.) { return Some(ink); }
        *self.pigment.get_or_init(|| {
            let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let pixels = state.resident.as_ref()?;
            let Some(p) = pixels.iter().filter(|p| p.alpha()>0.)
                .max_by(|a,b| a.alpha().total_cmp(&b.alpha())) else {
                return Some(Pixel::TRANSPARENT);
            };
            let [r,g,b,a] = p.components();
            let ink = Pixel::from_straight([r/a,g/a,b/a,1.]).ok()?;
            pixels.iter().all(|p| ink.scaled(p.alpha()) == *p).then_some(ink)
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
            coat_sequence: 0,
            material: None,
            id,
            state: Mutex::new(State {
                pending: None,
                resolved_empty: false,
                resident: Some(Arc::new(pixels.into_boxed_slice())),
                compact: None,
                coat: None,
                backing: None,
                pool: Weak::new(),
            }),
            empty,
            check_empty: false,
            ink: None,
            solid: Default::default(),
            pigment: Default::default(),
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
            state.resolve()?;
            // Display snapshots must not discard the ink plane needed by
            // the next dab. Eviction still releases both representations.
            if state.resident.is_none() {
                let compact = state.compact.as_ref().filter(|c| c.2 || self.material.is_some()).cloned();
                // A viewport pin must not destroy the next pressure stamp's inputs.
                // The immutable base is shared with stroke undo, not duplicated.
                let coat = if self.coat_sequence != 0 { state.coat.clone() } else { None };
                state.expand();
                state.compact = compact;
                state.coat = coat;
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
    /// Short display reads on GPU-backed color tiles should not force a CPU expansion.
    pub(crate) fn device_row(&self, y:usize, row:&mut [paint_ops::Rgba;64]) -> Result<bool> {
        if !self.check_empty { return Ok(false); }
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let Some(pending) = state.pending.as_ref().filter(|p| p.source.flags & 4 != 0)
            else { return Ok(false) };
        pending.source.page.read_rgba_span(y*64, row).map_err(crate::Error::Storage)
    }

    pub(crate) fn copy_span(&self, start: usize, output: &mut [Pixel]) -> Result<()> {
        let end = start + output.len();
        {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            // A picker or sample probe does not need to expand a full tile.
            if output.len()<16 {
                if let Some(pending) = state.pending.as_ref().filter(|p| p.source.flags & 4 != 0) {
                    let mut rgba = [[0.;4]; 16];
                    if pending.source.page.read_rgba_span(start, &mut rgba[..output.len()])
                        .map_err(crate::Error::Storage)? {
                        for (dst, value) in output.iter_mut().zip(rgba) {
                            *dst = Pixel::from_device(value);
                        }
                        return Ok(());
                    }
                }
                if let Some(raw) = state.pending_color()? {
                    for (dst, src) in output.iter_mut().zip(raw[4*start..4*end].chunks_exact(4)) {
                        *dst = Pixel::from_device([src[0], src[1], src[2], src[3]]);
                    }
                    return Ok(());
                }
                if let Some(DeferredPlane{source,projection:Some(p)})=&state.pending {
                    let raw=source.page.read().map_err(crate::Error::Storage)?;
                    for (i,v) in (start..end).zip(output) { *v=p.pixel(i,raw[i]); }
                    return Ok(());
                }
            }
            state.resolve()?;
            if let Some((ink, values, base)) = &state.coat {
                for ((p, &a), &dst) in output.iter_mut().zip(&values[start..end]).zip(&base[start..end]) {
                    *p = ink.map_or_else(|| dst.scaled(a), |color| color.scaled(a).over(dst));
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
        if !self.check_empty { return self.empty; }
        let mut state=self.state.lock().unwrap_or_else(|e|e.into_inner());
        if let Some(DeferredPlane { source, projection: None }) = &state.pending {
            if let Some(empty) = source.page.rgba_empty() {
                return empty;
            }
        }
        if let Some(DeferredPlane{source,projection:Some(p)})=&state.pending {
            if !p.erase {
                if let Some(changed) = source.page.changed_from_implicit() { return !changed; }
            }
            if let Ok(raw)=source.page.read() {
                return raw.iter().enumerate().all(|(i,v)|p.pixel(i,*v).alpha()==0.);
            }
        }
        if let Ok(Some(raw)) = state.pending_color() {
            return raw.chunks_exact(4).all(|v| v[3] == 0.);
        }
        state.resolve().is_ok() && state.resolved_empty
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
