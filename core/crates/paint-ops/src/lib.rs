//! Pure numeric requests shared by CPU and GPU. Coordinates are tile-local f32;
//! document ownership, histories and publishing deliberately live above this layer.
use std::{fmt::Debug, ops::Deref, sync::Arc};

pub mod adjustment;
pub use adjustment::AdjustmentOp;
pub mod batching;
pub mod replay_outline;
pub mod sdf;

pub type Rgba = [f32; 4];
pub const MAX_SAMPLES: usize = 8_000_000;
pub const MAX_SOURCE_TILES: usize = 2048;

#[derive(Clone, Debug)]
pub struct Grid {
    pub origin: [i32; 2],
    pub width: u32,
    pub height: u32,
    pub cell: f32,
    pub vectors: Vec<[f32; 2]>,
}
impl Grid {
    pub fn at(&self, x: i32, y: i32) -> [f32; 2] {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            [0.; 2]
        } else {
            self.vectors[(y as u32 * self.width + x as u32) as usize]
        }
    }
    pub fn sample(&self, x: f32, y: f32) -> [f32; 2] {
        let x = (x - self.origin[0] as f32) / self.cell;
        let y = (y - self.origin[1] as f32) / self.cell;
        let (ix, iy) = (x.floor() as i32, y.floor() as i32);
        let (fx, fy) = (x - x.floor(), y - y.floor());
        let (a, b, c, d) = (
            self.at(ix, iy),
            self.at(ix + 1, iy),
            self.at(ix, iy + 1),
            self.at(ix + 1, iy + 1),
        );
        [0, 1].map(|k| lerp(lerp(a[k], b[k], fx), lerp(c[k], d[k], fx), fy))
    }
    fn validate(&self) -> Result<(), String> {
        let count = u64::from(self.width) * u64::from(self.height);
        if self.width == 0
            || self.height == 0
            || count > MAX_SAMPLES as u64
            || count as usize != self.vectors.len()
            || !self.cell.is_finite()
            || self.cell < 1.
            || self.origin.iter().any(|v| v.unsigned_abs() > 4_000_000)
            || self
                .vectors
                .iter()
                .flatten()
                .any(|v| !v.is_finite() || v.abs() > 2_000_000.)
        {
            return Err("invalid displacement grid".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct ElasticOp {
    pub grid: Grid,
    /// Output node rectangle, in the grid's node coordinates.
    pub start: [u32; 2],
    pub size: [u32; 2],
    pub center: [f32; 2],
    pub delta: [f32; 2],
    pub radius: f32,
    pub strength: f32,
    pub density: f32,
    pub time: f32,
    pub speed: f32,
    pub tool: u32,
    pub selection: Vec<f32>,
}
#[derive(Clone, Debug)]
pub struct SourceTile {
    pub coord: [i32; 2],
    pub pixels: Arc<SourcePixels>,
}
#[derive(Debug)]
pub struct SourcePixels {
    values: Box<[Rgba]>,
    valid: bool,
}
impl Deref for SourcePixels {
    type Target = [Rgba];
    fn deref(&self) -> &[Rgba] {
        &self.values
    }
}
impl SourceTile {
    pub fn is_valid(&self) -> bool {
        self.pixels.valid && self.coord.iter().all(|x| x.unsigned_abs() <= 62500)
    }
    pub fn new(coord: [i32; 2], pixels: Vec<Rgba>) -> Self {
        let valid = pixels.len() == 4096
            && pixels.iter().all(|p| {
                p.iter().all(|x| x.is_finite() && (0. ..=1.).contains(x))
                    && p[..3].iter().all(|x| *x <= p[3])
            });
        Self {
            coord,
            pixels: Arc::new(SourcePixels {
                values: pixels.into_boxed_slice(),
                valid,
            }),
        }
    }
}
#[derive(Clone, Debug)]
pub struct RemapOp {
    pub grid: Grid,
    /// Source tiles sorted lexicographically by (x, y). Missing tiles use white/transparent.
    pub source: Vec<SourceTile>,
    pub white: [u32; 2],
    pub tiles: Vec<[i32; 2]>,
    /// One coverage per output pixel; empty means no selection.
    pub selection: Vec<f32>,
    /// 1 = final, 2/4 = inexpensive local block preview.
    pub stride: u32,
    pub cubic: bool,
}
#[derive(Clone, Debug)]
pub enum Operator {
    Adjustment(AdjustmentOp),
    Elastic(ElasticOp),
    Remap(RemapOp),
    /// One color per stride block. Alpha -1 marks identity: the caller copies
    /// original pixels exactly. Only unselected, bilinear previews support this.
    RemapBlocks(RemapOp),
}

pub type BlurSegment = ([f32; 2], [f32; 2], f32);
pub struct BlurBlock<'a> {
    pub radius: usize,
    pub side: usize,
    pub origin: [i64; 2],
    pub dims: [u32; 2],
    pub passes: usize,
    pub segments: &'a [BlurSegment],
    pub effect: Option<(u32, [f32; 4])>,
}

/// Rasterize pixel-centred tip coverage independently of document storage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TipGrid {
    pub size: [u32; 2],
    pub origin: [f32; 2],
    pub rotation: [f32; 2],
    pub profile: [f32; 2], // core/shoulder or image half-extents
    pub aspect: f32,
    pub image: [u32; 2],
}

/// Constant white source, stored directly in brush descriptors.
pub const WHITE_SOURCE: u64 = u64::MAX-1;
/// Immutable tile versions. Zero denotes the layer default or an empty ledger.
pub struct StampTile {
    /// A transparent paint base or an opaque white erase base.
    pub implicit_coat: bool,
    pub taps: [u64;4],
    pub xy: [u32; 2],
    pub versions: [u64; 3], // current, base, accumulated coverage
    pub next: [u64; 2],
}
#[derive(Clone, Copy)]
pub struct PairedTip<'a> {
    pub center:[f32;2], pub profile:[f32;2], pub rotation:[f32;2],
    pub image:[u32;2], pub mask:Option<&'a std::sync::Arc<[u8]>>, pub flip:[f32;2],
    pub flow:f32, pub mode:u32,
}
#[derive(Clone,Copy)]
pub struct Stamp<'a> {
    pub stroke_id: u64,
    pub paired: Option<PairedTip<'a>>,
    pub darken: Option<&'a (dyn Fn(u32, u32, &mut [f32]) + Sync)>,
    pub tip_burn: Option<[f64;2]>,
    pub selection: &'a [Option<Arc<[f32]>>],
    pub white: [u32;2],
    pub lock_alpha: bool,
    pub finger: bool,
    pub smudge: Option<([u32;2], [f64;2])>,
    pub bounds: [u32; 4],
    pub center: [f32; 2],
    pub profile: [f32; 2],
    pub color: Rgba,
    pub flow: f32,
    pub cap: Option<(f32, f32)>,
    pub erase: bool,
    pub image: [u32; 2],
    pub rotation: [f32; 2],
    pub mask: Option<&'a std::sync::Arc<[u8]>>,
    pub paper_depth: f32,
    pub paper: Option<&'a std::sync::Arc<Vec<f32>>>,
    pub period: [u32; 2],
    pub compact: bool,
    pub defer_coverage: bool,
}
/// Read-only scalar snapshot. A page may outlive the working atlas slot.
pub trait CoveragePage: Debug + Send + Sync {
    /// Exact final occupancy relative to the implicit background, if known.
    fn changed_from_implicit(&self) -> Option<bool> { None }
    /// Optional short read from an immutable RGBA tile. False requests full resolution.
    fn plan_rgba_rows(&self, _mask:u64) {}
    fn read_rgba_span(&self, _start:usize, _out:&mut [Rgba]) -> Result<bool,String> { Ok(false) }
    fn rgba_empty(&self) -> Option<bool> { None }
    fn changed_from_stroke_base(&self, _stroke_id: u64) -> Option<bool> { None }
    fn read(&self) -> Result<Arc<Vec<f32>>, String>;
}
#[derive(Debug, Clone)]
pub struct PendingCoverage {
    pub page: Arc<dyn CoveragePage>,
    pub flags: u32,
}
pub struct StampResult {
    pub pending: Option<PendingCoverage>,
    pub alpha: Option<Vec<f32>>,
    pub color: Option<Vec<Rgba>>,
    pub coverage: Option<Vec<f32>>,
}

/// Immutable premultiplied carrier sampled in normalized tip coordinates.
/// An immutable pair of carrier and deposition grids, owned by one device.
pub trait WetDeviceInk: Debug + Send + Sync {
    fn as_any(&self) -> &dyn std::any::Any;
    fn read(&self, deposit: bool) -> Result<Vec<Rgba>, String>;
}
pub type WetHandle = Arc<dyn WetDeviceInk>;
pub type CommitWake = Box<dyn FnOnce() + Send>;
pub type CoverageCompletion = std::sync::mpsc::Receiver<Result<(), String>>;
pub struct WetMixInput<'a> {
    pub prior: Option<&'a WetHandle>,
    pub initial: &'a [Rgba],
    pub taps: &'a [(u64,u32)],
    pub weights: &'a [Rgba],
    pub settings: Rgba,
}
pub struct WetGrid<'a> {
    pub resident_tiles: usize,
    pub device: Option<&'a WetHandle>,
    pub ink: &'a [Rgba],
    pub edge: u32,
    pub diameter: [f32; 2],
}

pub trait Executor: Debug + Send + Sync {
    fn queue_coverage(&self, _id: u64, _ink: Option<WetHandle>, _temporary: Box<dyn Send>, _wake: Option<CommitWake>) -> Option<CoverageCompletion> {
        None
    }
    fn wet_stamp(&self, _stamp:&Stamp<'_>, _grid:&WetGrid<'_>, _tiles:&[StampTile],
        _fetch:&dyn Fn(usize,usize)->Option<Vec<Rgba>>)
        ->Option<Vec<(PendingCoverage,Option<PendingCoverage>)>> { None }
    /// Tap a few exact pixels of still-resident versions for carrier pickup.
    fn wet_mix(&self, _input: WetMixInput<'_>, _fetch: &dyn Fn(usize)->Option<Rgba>) -> Option<WetHandle> { None }

    /// Finish staging live immutable versions before handing them to history.
    fn finish_coverage(&self, _stroke_id:u64, _ink: Option<&WetHandle>) -> Result<(), String> { Ok(()) }
    /// Optional warmup. The normal stamp path validates residency again.
    fn prepare_material(&self, _primary: Option<&std::sync::Arc<[u8]>>,
        _secondary: Option<&std::sync::Arc<[u8]>>, _paper: Option<&std::sync::Arc<Vec<f32>>>) {}
    /// Maximum plain scalar tiles per dispatch. Selection and secondary
    /// masks have separate descriptor limits and keep the smaller page.
    fn scalar_stamp_capacity(&self) -> usize { 512 }
    fn stamp_supported(&self) -> bool {
        false
    }
    fn stamp(
        &self,
        _stamp: &Stamp<'_>,
        _tiles: &[StampTile],
        _fetch: &dyn Fn(usize, usize) -> Option<Vec<Rgba>>,
    ) -> Option<Vec<StampResult>> {
        None
    }

    fn raster_tip(&self, _grid: TipGrid, _texels: &[u8]) -> Option<Arc<Vec<f32>>> {
        None
    }
    /// Return the interior only. None asks the caller to replay the original on CPU.
    fn blur(&self, _src: &[Rgba], _block: &BlurBlock<'_>) -> Option<Vec<Rgba>> {
        None
    }
    fn execute(&self, operator: &Operator) -> Result<Vec<Rgba>, String>;
    fn name(&self) -> String;
    fn prepare_sources(&self, _sources: &[SourceTile]) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/lib_tests.rs"]
mod tests;
#[derive(Debug, Default)]
pub struct Cpu;

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a * (1. - t) + b * t
}
pub fn smooth_kernel(r: f32, density: f32) -> f32 {
    let inner = density * 0.85;
    let t = ((r - inner) / (1. - inner)).clamp(0., 1.);
    1. - t * t * (3. - 2. * t)
}
impl ElasticOp {
    fn pixel(&self, index: usize) -> Rgba {
        let x = self.grid.origin[0] as f32
            + (self.start[0] + index as u32 % self.size[0]) as f32 * self.grid.cell;
        let y = self.grid.origin[1] as f32
            + (self.start[1] + index as u32 / self.size[0]) as f32 * self.grid.cell;
        let v = [x - self.center[0], y - self.center[1]];
        let r = (v[0] * v[0] + v[1] * v[1]).sqrt() / self.radius;
        let before = self.grid.sample(x, y);
        let weight = self.strength * smooth_kernel(r, self.density) * self.selection[index];
        if weight <= 0. {
            return [before[0], before[1], 0., 0.];
        }
        if self.tool == 3 {
            let d = before.map(|v| {
                let v = v * (1. - weight).max(0.);
                if v.abs() < 0.0001 {
                    0.
                } else {
                    v
                }
            });
            return [d[0], d[1], 0., 0.];
        }
        let shift = match self.tool {
            0 => [-self.delta[0] * weight, -self.delta[1] * weight],
            1 => {
                let s = (-weight * self.speed * self.time * 2.).exp() - 1.;
                [v[0] * s, v[1] * s]
            }
            _ => {
                let angle = -weight * self.speed * self.time * std::f32::consts::TAU;
                let (s, c) = angle.sin_cos();
                [v[0] * c - v[1] * s - v[0], v[0] * s + v[1] * c - v[1]]
            }
        };
        let q = [x + shift[0], y + shift[1]];
        let d = self.grid.sample(q[0], q[1]);
        // Local stiffness damps grid curvature, without pulling a uniform translation
        // toward zero. Reconstruction is deliberately exempt from this relaxation.
        let h = self.grid.cell;
        let neighbours = [
            self.grid.sample(q[0] - h, q[1]),
            self.grid.sample(q[0] + h, q[1]),
            self.grid.sample(q[0], q[1] - h),
            self.grid.sample(q[0], q[1] + h),
        ];
        let next = [0, 1].map(|k| {
            shift[k]
                + lerp(
                    d[k],
                    neighbours.iter().map(|n| n[k]).sum::<f32>() * 0.25,
                    weight * 0.12,
                )
        });
        [next[0], next[1], 0., 0.]
    }
}
fn cubic_weight(x: f32) -> f32 {
    let x = x.abs();
    if x < 1. {
        1.5 * x * x * x - 2.5 * x * x + 1.
    } else if x < 2. {
        -0.5 * x * x * x + 2.5 * x * x - 4. * x + 2.
    } else {
        0.
    }
}
impl RemapOp {
    fn block(&self, index: usize) -> Rgba {
        let side = 64 / self.stride as usize;
        let tile = self.tiles[index / (side * side)];
        let x = tile[0] * 64 + (index % side) as i32 * self.stride as i32;
        let y = tile[1] * 64 + ((index / side) % side) as i32 * self.stride as i32;
        let d = self.grid.sample(x as f32, y as f32);
        if d == [0.; 2] {
            [0., 0., 0., -1.]
        } else {
            self.sample(x as f32 + d[0], y as f32 + d[1])
        }
    }
    fn pixels(&self) -> Vec<Rgba> {
        if self.stride == 1 {
            return (0..self.tiles.len() * 4096)
                .map(|i| self.pixel(i))
                .collect();
        }
        let mut out = vec![[0.; 4]; self.tiles.len() * 4096];
        let stride = self.stride as usize;
        for (t, tile) in self.tiles.iter().enumerate() {
            for y in (0..64).step_by(stride) {
                for x in (0..64).step_by(stride) {
                    let px = tile[0] * 64 + x as i32;
                    let py = tile[1] * 64 + y as i32;
                    let d = self.grid.sample(px as f32, py as f32);
                    let sample = if d == [0.; 2] {
                        [0.; 4]
                    } else {
                        self.sample(px as f32 + d[0], py as f32 + d[1])
                    };
                    for dy in 0..stride {
                        for dx in 0..stride {
                            let index = t * 4096 + (y + dy) * 64 + x + dx;
                            let original = self.source_at(px + dx as i32, py + dy as i32);
                            let selected = if self.selection.is_empty() {
                                1.
                            } else {
                                self.selection[index]
                            };
                            out[index] = if d == [0.; 2] || selected == 0. {
                                original
                            } else {
                                [0, 1, 2, 3].map(|k| lerp(original[k], sample[k], selected))
                            };
                        }
                    }
                }
            }
        }
        out
    }
    fn source_at(&self, x: i32, y: i32) -> Rgba {
        let key = [x.div_euclid(64), y.div_euclid(64)];
        if let Ok(i) = self.source.binary_search_by_key(&key, |t| t.coord) {
            self.source[i].pixels[(y.rem_euclid(64) * 64 + x.rem_euclid(64)) as usize]
        } else if x >= 0 && y >= 0 && x < self.white[0] as i32 && y < self.white[1] as i32 {
            [1.; 4]
        } else {
            [0.; 4]
        }
    }
    fn sample(&self, x: f32, y: f32) -> Rgba {
        self.try_sample_with(x, y, &mut |x, y| {
            Ok::<_, std::convert::Infallible>(self.source_at(x, y))
        })
        .unwrap()
    }
    fn try_sample_with<E>(
        &self,
        x: f32,
        y: f32,
        source: &mut impl FnMut(i32, i32) -> Result<Rgba, E>,
    ) -> Result<Rgba, E> {
        let (ix, iy) = (x.floor() as i32, y.floor() as i32);
        let (fx, fy) = (x - x.floor(), y - y.floor());
        if !self.cubic {
            let (a, b, c, d) = (
                source(ix, iy)?,
                source(ix + 1, iy)?,
                source(ix, iy + 1)?,
                source(ix + 1, iy + 1)?,
            );
            return Ok([0, 1, 2, 3].map(|k| lerp(lerp(a[k], b[k], fx), lerp(c[k], d[k], fx), fy)));
        }
        let mut out = [0.; 4];
        let first = source(ix, iy)?;
        let mut uniform = true;
        for dy in -1..=2 {
            for dx in -1..=2 {
                let w = cubic_weight(dx as f32 - fx) * cubic_weight(dy as f32 - fy);
                let p = source(ix + dx, iy + dy)?;
                uniform &= p == first;
                for k in 0..4 {
                    out[k] += p[k] * w;
                }
            }
        }
        if uniform {
            return Ok(first);
        }
        out[3] = out[3].clamp(0., 1.);
        for k in 0..3 {
            out[k] = out[k].clamp(0., out[3]);
        }
        Ok(out)
    }
    fn pixel(&self, index: usize) -> Rgba {
        self.try_pixel_with(index, |x, y| {
            Ok::<_, std::convert::Infallible>(self.source_at(x, y))
        })
        .unwrap()
    }
    /// Evaluate a pixel with bounded, fallible source access instead of staging
    /// the whole source footprint. The caller validates the request and index.
    pub fn try_pixel_with<E>(
        &self,
        index: usize,
        mut source: impl FnMut(i32, i32) -> Result<Rgba, E>,
    ) -> Result<Rgba, E> {
        let tile = self.tiles[index / 4096];
        let offset = (index % 4096) as i32;
        let (x, y) = (tile[0] * 64 + offset % 64, tile[1] * 64 + offset / 64);
        let selected = if self.selection.is_empty() {
            1.
        } else {
            self.selection[index]
        };
        let original = source(x, y)?;
        if selected == 0. {
            return Ok(original);
        }
        let stride = self.stride as i32;
        let (px, py) = (x.div_euclid(stride) * stride, y.div_euclid(stride) * stride);
        let d = self.grid.sample(px as f32, py as f32);
        if d == [0., 0.] {
            return Ok(original);
        }
        let sampled = self.try_sample_with(px as f32 + d[0], py as f32 + d[1], &mut source)?;
        Ok([0, 1, 2, 3].map(|k| lerp(original[k], sampled[k], selected)))
    }
}
impl Operator {
    pub fn count(&self) -> usize {
        match self {
            Self::Adjustment(v) => v.pixels.len(),
            Self::Elastic(v) => (v.size[0] as usize) * (v.size[1] as usize),
            Self::Remap(v) => v.tiles.len() * 4096,
            Self::RemapBlocks(v) => v.tiles.len() * 4096 / (v.stride.max(1) as usize).pow(2),
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        let count = self.count();
        if count == 0 || count > MAX_SAMPLES {
            return Err("operator work budget".into());
        }
        if let Self::Adjustment(v) = self {
            return v.validate();
        }
        let (grid, weights) = match self {
            Self::Adjustment(_) => unreachable!(),
            Self::Elastic(v) => {
                if v.size.contains(&0)
                    || v.start[0]
                        .checked_add(v.size[0])
                        .is_none_or(|x| x > v.grid.width)
                    || v.start[1]
                        .checked_add(v.size[1])
                        .is_none_or(|y| y > v.grid.height)
                    || v.tool > 3
                    || !v.radius.is_finite()
                    || !(0.5..=7500.).contains(&v.radius)
                    || [v.strength, v.density, v.speed]
                        .iter()
                        .any(|x| !x.is_finite() || !(0. ..=1.).contains(x))
                    || !v.time.is_finite()
                    || !(0. ..=0.25).contains(&v.time)
                    || v.center
                        .iter()
                        .chain(&v.delta)
                        .any(|x| !x.is_finite() || x.abs() > 4_000_000.)
                    || v.selection.len() != count
                {
                    return Err("invalid elastic request".into());
                }
                (&v.grid, &v.selection)
            }
            Self::Remap(v) | Self::RemapBlocks(v) => {
                if matches!(self, Self::RemapBlocks(_))
                    && (v.stride == 1 || v.cubic || !v.selection.is_empty())
                {
                    return Err("invalid compact preview".into());
                }
                if ![1, 2, 4].contains(&v.stride)
                    || v.white.iter().any(|x| *x > 1_000_000)
                    || v.source.len() > MAX_SOURCE_TILES
                    || (!v.selection.is_empty() && v.selection.len() != count)
                    || v.tiles.iter().flatten().any(|x| x.unsigned_abs() > 62500)
                    || v.source.windows(2).any(|w| w[0].coord >= w[1].coord)
                    || v.source.iter().any(|t| {
                        t.coord.iter().any(|x| x.unsigned_abs() > 62500) || !t.pixels.valid
                    })
                {
                    return Err("invalid remap request".into());
                }
                (&v.grid, &v.selection)
            }
        };
        grid.validate()?;
        if weights
            .iter()
            .any(|x| !x.is_finite() || !(0. ..=1.).contains(x))
        {
            return Err("invalid coverage".into());
        }
        Ok(())
    }
}
impl Executor for Cpu {
    fn name(&self) -> String {
        "CPU".into()
    }
    fn execute(&self, op: &Operator) -> Result<Vec<Rgba>, String> {
        op.validate()?;
        Ok(match op {
            Operator::Adjustment(v) => v.pixels.iter().map(|p| v.pixel(*p)).collect(),
            Operator::Elastic(v) => (0..op.count()).map(|i| v.pixel(i)).collect(),
            Operator::Remap(v) => v.pixels(),
            Operator::RemapBlocks(v) => (0..op.count()).map(|i| v.block(i)).collect(),
        })
    }
}

/// Shared host/shader wire plan. Integer metadata uses bit patterns, never lossy float casts.
/// First 12 vec4s are the header, followed by grid, weights, output keys, source keys and pixels.
pub fn pack(op: &Operator) -> Result<Vec<Rgba>, String> {
    pack_inner(op, None)
}
/// Slots address immutable source tiles in a separate GPU storage binding.
pub fn pack_with_sources(op: &Operator, slots: &[u32]) -> Result<Vec<Rgba>, String> {
    let expected = match op {
        Operator::Adjustment(_) | Operator::Elastic(_) => 0,
        Operator::Remap(v) | Operator::RemapBlocks(v) => v.source.len(),
    };
    if slots.len() != expected || slots.iter().any(|v| *v >= MAX_SOURCE_TILES as u32) {
        return Err("invalid source slots".into());
    }
    pack_inner(op, Some(slots))
}
fn pack_inner(op: &Operator, slots: Option<&[u32]>) -> Result<Vec<Rgba>, String> {
    op.validate()?;
    if let Operator::Adjustment(v) = op {
        return Ok(v.pack());
    }
    let (grid, weights) = match op {
        Operator::Adjustment(_) => unreachable!(),
        Operator::Elastic(v) => (&v.grid, &v.selection),
        Operator::Remap(v) | Operator::RemapBlocks(v) => (&v.grid, &v.selection),
    };
    let extra = match op {
        Operator::Adjustment(_) | Operator::Elastic(_) => 0,
        Operator::Remap(v) | Operator::RemapBlocks(v) => {
            v.tiles.len() + v.source.len() * if slots.is_some() { 1 } else { 4097 }
        }
    };
    let mut data = Vec::with_capacity(12 + grid.vectors.len() + weights.len() + extra);
    data.resize(12, [0.; 4]);
    data[0] = [
        f32::from_bits(match op {
            Operator::Adjustment(_) | Operator::Elastic(_) => 0,
            Operator::Remap(_) => 1,
            Operator::RemapBlocks(_) => 2,
        }),
        f32::from_bits(op.count() as u32),
        f32::from_bits(grid.width),
        f32::from_bits(grid.height),
    ];
    data[1] = [grid.origin[0] as f32, grid.origin[1] as f32, grid.cell, 0.];
    data[1][3] = f32::from_bits(u32::from(slots.is_some()));
    data.extend(grid.vectors.iter().map(|v| [v[0], v[1], 0., 0.]));
    data[2][0] = f32::from_bits(data.len() as u32);
    data[2][1] = f32::from_bits(weights.len() as u32);
    data.extend(weights.iter().map(|w| [*w, 0., 0., 0.]));
    match op {
        Operator::Adjustment(_) => unreachable!(),
        Operator::Elastic(v) => {
            data[3] = [
                v.start[0] as f32,
                v.start[1] as f32,
                v.size[0] as f32,
                v.size[1] as f32,
            ];
            data[4] = [v.center[0], v.center[1], v.delta[0], v.delta[1]];
            data[5] = [v.radius, v.strength, v.density, v.time];
            data[6] = [v.speed, f32::from_bits(v.tool), 0., 0.];
        }
        Operator::Remap(v) | Operator::RemapBlocks(v) => {
            data[3] = [
                f32::from_bits(data.len() as u32),
                f32::from_bits(v.tiles.len() as u32),
                f32::from_bits(v.stride),
                f32::from_bits(u32::from(v.cubic)),
            ];
            data.extend(v.tiles.iter().map(|p| [p[0] as f32, p[1] as f32, 0., 0.]));
            data[4] = [
                f32::from_bits(data.len() as u32),
                f32::from_bits(v.source.len() as u32),
                v.white[0] as f32,
                v.white[1] as f32,
            ];
            let pixels = data.len() + v.source.len();
            data.extend(v.source.iter().enumerate().map(|(i, t)| {
                [
                    t.coord[0] as f32,
                    t.coord[1] as f32,
                    f32::from_bits(slots.map_or((pixels + i * 4096) as u32, |s| s[i] * 4096)),
                    0.,
                ]
            }));
            if slots.is_none() {
                for t in &v.source {
                    data.extend_from_slice(&t.pixels);
                }
            }
        }
    }
    Ok(data)
}
