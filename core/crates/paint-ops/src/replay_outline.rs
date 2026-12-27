//! Replay an already resolved dab at two sizes, without reconstructing a contour.
//! Values are geometry coverage, independent of color and destination pixels.

pub const MAX_TILE_PIXELS: usize = 64 * 64;
pub const MAX_MASK_PIXELS: usize = 8 * 1024 * 1024;
pub type Coverage = [u8; 4];
pub type Result<T> = std::result::Result<T, &'static str>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Primary,
    Paint,
}
#[derive(Clone, Copy, Debug)]
pub struct ReplayDab {
    pub center: [f64; 2],
    /// Actual pressure/dynamic radius after resolving the primary dab.
    pub radius: f64,
    pub outside: f64,
    pub inside: f64,
    /// True only when the captured paint sampler equals the primary sampler.
    pub shared_source: bool,
}
impl ReplayDab {
    fn validate(&self) -> Result<()> {
        if self
            .center
            .iter()
            .any(|v| !v.is_finite() || v.abs() > 2_000_000.)
            || !self.radius.is_finite()
            || self.radius <= 0.
            || self.radius > 1_000_000.
            || [self.outside, self.inside]
                .iter()
                .any(|v| !v.is_finite() || !(0. ..=2000.).contains(v))
        {
            return Err("invalid replay dab");
        }
        Ok(())
    }
    fn position(&self, pixel: [f64; 2], radius: f64) -> Option<[f64; 2]> {
        (radius > 0.).then(|| {
            [0, 1].map(|i| self.center[i] + (pixel[i] - self.center[i]) * self.radius / radius)
        })
    }
}
fn allocate<T: Clone>(n: usize, value: T) -> Result<Vec<T>> {
    let mut output = Vec::new();
    output
        .try_reserve_exact(n)
        .map_err(|_| "replay allocation limit")?;
    output.resize(n, value);
    Ok(output)
}
fn quantize(value: f32) -> Result<u8> {
    if !value.is_finite() || !(0. ..=1.).contains(&value) {
        return Err("invalid replay coverage");
    }
    Ok((value * 255.).round() as u8)
}

/// Accumulate one bounded rectangle into a private max-union candidate.
/// The callback receives coordinates in the original dab's sampling space.
/// The caller supplies the scaled footprint bounds and must keep callbacks pure.
/// Errors never modify `previous`; clipped/cancelled tail replay can restore it.
pub fn accumulate(
    dab: &ReplayDab,
    origin: [i32; 2],
    size: [u32; 2],
    previous: &[Coverage],
    mut sample: impl FnMut(Source, [f64; 2]) -> Result<f32>,
) -> Result<Vec<Coverage>> {
    dab.validate()?;
    let count = u64::from(size[0]) * u64::from(size[1]);
    if size.contains(&0)
        || size.iter().any(|v| *v > 64)
        || count > MAX_TILE_PIXELS as u64
        || count as usize != previous.len()
        || origin.iter().any(|v| v.unsigned_abs() > 2_000_000)
    {
        return Err("invalid replay tile");
    }
    let mut output = allocate(count as usize, [0; 4])?;
    output.copy_from_slice(previous);
    for y in 0..size[1] {
        for x in 0..size[0] {
            let i = (y * size[0] + x) as usize;
            let pixel = [
                f64::from(origin[0]) + f64::from(x) + 0.5,
                f64::from(origin[1]) + f64::from(y) + 0.5,
            ];
            for (channel, radius) in [dab.radius + dab.outside, (dab.radius - dab.inside).max(0.)]
                .into_iter()
                .enumerate()
            {
                if output[i][channel] == 255 && output[i][channel + 2] == 255 {
                    continue;
                }
                let value = match dab.position(pixel, radius) {
                    Some(position) => quantize(sample(Source::Primary, position)?)?,
                    None => 0,
                };
                output[i][channel] = output[i][channel].max(value);
                let paint = if dab.shared_source {
                    value
                } else {
                    match dab.position(pixel, radius) {
                        Some(position) => quantize(sample(Source::Paint, position)?)?,
                        None => 0,
                    }
                };
                output[i][channel + 2] = output[i][channel + 2].max(paint);
            }
        }
    }
    Ok(output)
}
/// Saturating geometric subtraction, with an optional primary-envelope clip.
/// Unlike color-over, repeated identical dabs cannot darken or thicken the ring.
pub fn coverage(value: Coverage, allow_overflow: bool) -> f32 {
    let paint = value[2].saturating_sub(value[3]);
    f32::from(if allow_overflow {
        paint
    } else {
        paint.min(value[0].saturating_sub(value[1]))
    }) / 255.
}
pub fn compose(values: &[Coverage], allow_overflow: bool) -> Result<Vec<f32>> {
    if values.len() > MAX_MASK_PIXELS {
        return Err("replay mask pixel limit");
    }
    let mut output = allocate(values.len(), 0.)?;
    for (out, &value) in output.iter_mut().zip(values) {
        *out = coverage(value, allow_overflow);
    }
    Ok(output)
}

#[cfg(test)]
#[path = "tests/replay_outline_tests.rs"]
mod tests;
