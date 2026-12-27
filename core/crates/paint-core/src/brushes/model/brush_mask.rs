use crate::{Error, Result};

pub const MAX_BRUSH_MASK_EDGE: u32 = 4096;
pub const MAX_BRUSH_MASK_BYTES: usize = 16 * 1024 * 1024;
// Keep the exact f64 normalization used by bilinear interpolation, without
// issuing four floating point divisions per sample and mip level.
static NORMALIZED: [f64; 256] = {
    let mut values = [0.; 256];
    let mut i = 0;
    while i < values.len() {
        values[i] = i as f64 / 255.;
        i += 1;
    }
    values
};

#[derive(Debug)]
struct Level {
    width: u32,
    height: u32,
    coverage: std::sync::Arc<[u8]>,
}
/// Immutable coverage resource with bounded minification levels.
#[derive(Debug)]
pub struct BrushMask {
    levels: Vec<Level>,
    resource_id: Option<String>,
    spacing_bounds: (u32, u32),
}
impl BrushMask {
    pub fn new(width: u32, height: u32, coverage: Vec<u8>) -> Result<Self> {
        if width == 0 || height == 0 || width > MAX_BRUSH_MASK_EDGE || height > MAX_BRUSH_MASK_EDGE
        {
            return Err(Error::InvalidArgument("brush mask dimensions"));
        }
        let count = width as usize * height as usize;
        if count > MAX_BRUSH_MASK_BYTES || coverage.len() != count {
            return Err(Error::InvalidArgument("brush mask byte count"));
        }
        let mut bounds = (width, height, 0, 0);
        for (index, &alpha) in coverage.iter().enumerate() {
            if alpha != 0 {
                let (x, y) = (index as u32 % width, index as u32 / width);
                bounds = (
                    bounds.0.min(x),
                    bounds.1.min(y),
                    bounds.2.max(x + 1),
                    bounds.3.max(y + 1),
                );
            }
        }
        let spacing_bounds = if bounds.2 == 0 {
            (0, 0)
        } else {
            (bounds.2 - bounds.0, bounds.3 - bounds.1)
        };
        let mut levels = vec![Level {
            width,
            height,
            coverage: coverage.into(),
        }];
        while levels.last().is_some_and(|l| l.width > 1 || l.height > 1) {
            let before = levels.last().expect("base level");
            let width = before.width.div_ceil(2);
            let height = before.height.div_ceil(2);
            let mut pixels = vec![0; width as usize * height as usize];
            for y in 0..height {
                for x in 0..width {
                    let mut sum = 0u32;
                    let mut count = 0;
                    for sy in y * 2..(y * 2 + 2).min(before.height) {
                        for sx in x * 2..(x * 2 + 2).min(before.width) {
                            sum += u32::from(before.coverage[(sy * before.width + sx) as usize]);
                            count += 1;
                        }
                    }
                    pixels[(y * width + x) as usize] = ((sum + count / 2) / count) as u8;
                }
            }
            levels.push(Level {
                width,
                height,
                coverage: pixels.into(),
            });
        }
        Ok(Self {
            levels,
            resource_id: None,
            spacing_bounds,
        })
    }
    pub fn with_resource_id(mut self, id: String) -> Result<Self> {
        if id.len() != 64
            || !id
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(Error::InvalidArgument("brush mask resource identity"));
        }
        self.resource_id = Some(id);
        Ok(self)
    }
    pub fn resource_id(&self) -> Option<&str> {
        self.resource_id.as_deref()
    }
    pub fn dimensions(&self) -> (u32, u32) {
        (self.levels[0].width, self.levels[0].height)
    }
    pub(crate) fn shared_bytes(&self) -> &std::sync::Arc<[u8]> {
        &self.levels[0].coverage
    }
    pub fn coverage(&self) -> &[u8] {
        &self.levels[0].coverage
    }
    /// Stable conservative thickness, independent of stroke direction and rotation.
    pub(crate) fn spacing_scale(&self, roundness: f32) -> f64 {
        if self.spacing_bounds.0 == 0 {
            return 1.;
        }
        let (width, height) = self.dimensions();
        f64::from(self.spacing_bounds.0)
            .min(f64::from(self.spacing_bounds.1) * f64::from(roundness))
            / f64::from(width.max(height))
    }
    pub fn resident_bytes(&self) -> usize {
        self.levels.iter().map(|l| l.coverage.len()).sum()
    }
    pub(crate) fn lod(&self, diameter: f64) -> (usize, usize, f32) {
        let (w, h) = self.dimensions();
        let lod = (f64::from(w.max(h)) / diameter.max(0.001))
            .log2()
            .clamp(0., (self.levels.len() - 1) as f64);
        let lower = lod.floor() as usize;
        (
            lower,
            (lower + 1).min(self.levels.len() - 1),
            (lod - lower as f64) as f32,
        )
    }
    #[inline]
    pub(crate) fn sample(&self, u: f64, v: f64, lod: (usize, usize, f32)) -> f32 {
        let a = self.sample_level(u, v, lod.0);
        if lod.2 == 0. || lod.0 == lod.1 {
            return a;
        }
        a + (self.sample_level(u, v, lod.1) - a) * lod.2
    }
    #[inline]
    fn sample_level(&self, u: f64, v: f64, index: usize) -> f32 {
        let level = &self.levels[index];
        let x = (u * f64::from(level.width) - 0.5).clamp(0., f64::from(level.width - 1));
        let y = (v * f64::from(level.height) - 0.5).clamp(0., f64::from(level.height - 1));
        let (x0, y0) = (x as u32, y as u32);
        let (x1, y1) = (
            (x0 + 1).min(level.width - 1),
            (y0 + 1).min(level.height - 1),
        );
        let at = |x, y| NORMALIZED[level.coverage[(y * level.width + x) as usize] as usize];
        let left = at(x0, y0);
        let tx = x - f64::from(x0);
        let a = left + (at(x1, y0) - left) * tx;
        let left = at(x0, y1);
        let b = left + (at(x1, y1) - left) * tx;
        (a + (b - a) * (y - f64::from(y0))) as f32
    }
}
