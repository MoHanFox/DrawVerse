//! Bounded display-only mask raster, in the same unit square as the tip outline.
use crate::BrushMask;

pub const BRUSH_CURSOR_IMAGE_EDGE: u32 = 256;

// Twice-source coordinates avoid fractional padding for odd aspect ratios.
// Integral of a linear tent, scaled by 2*radius: every weight is an exact integer.
fn tent_integral(position: i64, center: i64, radius: i64) -> u64 {
    let z = position - center;
    if z <= -radius {
        0
    } else if z < 0 {
        ((z + radius) * (z + radius)) as u64
    } else if z < radius {
        (2 * radius * radius - (radius - z) * (radius - z)) as u64
    } else {
        (2 * radius * radius) as u64
    }
}
fn axis_weights(size: u32, extent: u32) -> Vec<Vec<(usize, u64)>> {
    let edge = i64::from(BRUSH_CURSOR_IMAGE_EDGE);
    let extent = i64::from(extent);
    let size = i64::from(size);
    let padding = (extent - size) * edge;
    (0..edge)
        .map(|i| {
            let start = (2 * i * extent - padding).clamp(0, size * 2 * edge);
            let end = (2 * (i + 1) * extent - padding).clamp(0, size * 2 * edge);
            if start >= end {
                return Vec::new();
            }
            let first = (start - edge).div_euclid(2 * edge).clamp(0, size);
            let last = (end + 3 * edge - 1).div_euclid(2 * edge).clamp(0, size);
            let weight = |center| {
                tent_integral(end, center, 2 * edge) - tent_integral(start, center, 2 * edge)
            };
            (first..last)
                .filter_map(|s| {
                    let mut amount = weight((2 * s + 1) * edge);
                    // Same repeated edge samples as BrushMask's bilinear reconstruction.
                    if s == 0 {
                        amount += weight(-edge);
                    }
                    if s == size - 1 {
                        amount += weight((2 * size + 1) * edge);
                    }
                    (amount > 0).then_some((s as usize, amount))
                })
                .collect()
        })
        .collect()
}

impl BrushMask {
    /// White straight RGBA8; source aspect is centred in a unit-diameter square.
    /// Area coverage is a display representation, independent of painting mip selection.
    pub fn cursor_rgba(&self) -> Vec<u8> {
        let (width, height) = self.dimensions();
        let extent = width.max(height);
        let xs = axis_weights(width, extent);
        let ys = axis_weights(height, extent);
        let denominator = (2 * u64::from(extent) * 4 * u64::from(BRUSH_CURSOR_IMAGE_EDGE)).pow(2);
        let edge = BRUSH_CURSOR_IMAGE_EDGE as usize;
        let mut rgba = vec![255; edge * edge * 4];
        for (y, rows) in ys.iter().enumerate() {
            for (x, columns) in xs.iter().enumerate() {
                let mut sum = 0_u64;
                for &(sy, wy) in rows {
                    for &(sx, wx) in columns {
                        sum += u64::from(self.coverage()[sy * width as usize + sx]) * wx * wy;
                    }
                }
                rgba[(y * edge + x) * 4 + 3] = ((sum + denominator / 2) / denominator) as u8;
            }
        }
        rgba
    }
}

#[cfg(test)]
#[path = "tests/brush_cursor_image_tests.rs"]
mod tests;
