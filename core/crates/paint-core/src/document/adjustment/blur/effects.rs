use super::{Adjustment, Color};

pub(super) fn halo(s: &Adjustment) -> usize {
    match s.kind {
        7 | 10 => 1,
        8 => 0,
        _ => s.parameters[0] as usize,
    }
}

fn random(x: u32, y: u32, seed: u32) -> f32 {
    let mut h =
        x.wrapping_mul(0x9e3779b9) ^ y.wrapping_mul(0x85ebca6b) ^ seed.wrapping_mul(0xc2b2ae35);
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb352d);
    h = (h ^ (h >> 15)).wrapping_mul(0x846ca68b);
    ((h ^ (h >> 16)) >> 8) as f32 / 8388608. - 1.
}

fn grain(x: u32, y: u32, seed: u32, mode: u32) -> f32 {
    match mode {
        1 => (0..6).map(|i| random(x, y, seed + i)).sum::<f32>() * 0.33,
        2 => {
            let smooth = |a: u32| {
                let t = (a % 8) as f32 / 8.;
                t * t * (3. - 2. * t)
            };
            let (u, v) = (smooth(x), smooth(y));
            let row = |j| random(x / 8, j, seed) * (1. - u) + random(x / 8 + 1, j, seed) * u;
            row(y / 8) * (1. - v) + row(y / 8 + 1) * v
        }
        _ => random(x, y, seed),
    }
}

pub(super) fn apply(
    src: Vec<Color>,
    s: &Adjustment,
    origin: [i64; 2],
    dims: [u32; 2],
    side: usize,
) -> Vec<Color> {
    let r = halo(s);
    let n = side + 2 * r;
    let mut out = vec![[0.; 4]; src.len()];
    if s.kind == 3 {
        let radius = r as f32;
        let sigma = (radius * (radius + 3.)).sqrt() / 3.;
        for y in r..r + side {
            for x in r..r + side {
                let px = (origin[0] + x as i64) as u32;
                let py = (origin[1] + y as i64) as u32;
                let phase = |a, b| {
                    (px.wrapping_mul(a).wrapping_add(py.wrapping_mul(b)) & 0xffffff) as f32
                        / 16777216.
                };
                let u = phase(12664746, 7353269);
                let v = phase(5340356, 9560334);
                let mut sum = [0.; 4];
                for k in 0..12 {
                    let angle = (u + k as f32 * 0.618_034).fract() * std::f32::consts::TAU;
                    let t = (v + k as f32 / 12.).fract();
                    let distance = radius.min(sigma * (-2. * (1. - t).max(0.00001).ln()).sqrt());
                    let (sin, cos) = angle.sin_cos();
                    let sx = (x as f32 + 0.5 + cos * distance) as usize;
                    let sy = (y as f32 + 0.5 + sin * distance) as usize;
                    for (channel, value) in sum.iter_mut().zip(src[sy * n + sx]) {
                        *channel += value;
                    }
                }
                out[y * n + x] = sum.map(|value| value / 12.);
            }
        }
        return out;
    }
    let amount = s.parameters[0] / 100.;
    if s.kind == 9 {
        // Align cells to the document even across tile and worker boundaries.
        let cell = r as i64;
        let bounds = |axis: usize| {
            let start = origin[axis] + cell;
            let end = (start + side as i64).min(dims[axis] as i64);
            (start.max(0) / cell)..(end.max(0) + cell - 1) / cell
        };
        for by in bounds(1) {
            for bx in bounds(0) {
                let span = |axis: usize, b: i64| {
                    (b * cell - origin[axis]) as usize
                        ..(((b + 1) * cell).min(dims[axis] as i64) - origin[axis]) as usize
                };
                let xs = span(0, bx);
                let ys = span(1, by);
                let mut sum = [0f64; 4];
                for y in ys.clone() {
                    for p in &src[y * n + xs.start..y * n + xs.end] {
                        for c in 0..4 {
                            sum[c] += p[c] as f64;
                        }
                    }
                }
                let avg = sum.map(|v| (v / (xs.len() * ys.len()) as f64) as f32);
                for y in ys {
                    out[y * n + xs.start..y * n + xs.end].fill(avg);
                }
            }
        }
        return out;
    }
    for y in r..r + side {
        for x in r..r + side {
            let i = y * n + x;
            let p = src[i];
            let a = p[3];
            if a == 0. {
                continue;
            }
            let mut q = p;
            for c in 0..3 {
                q[c] = match s.kind {
                    8 => {
                        let seed = if s.parameters[2] > 0. {
                            c as u32 * 7
                        } else {
                            0
                        };
                        p[c] + a
                            * amount
                            * grain(
                                (origin[0] + x as i64) as u32,
                                (origin[1] + y as i64) as u32,
                                seed,
                                s.parameters[1] as u32,
                            )
                    }
                    7 => {
                        let detail = |j: usize| p[c] * src[j][3] - src[j][c] * a;
                        p[c] + amount
                            * (detail(i - 1) + detail(i + 1) + detail(i - n) + detail(i + n))
                    }
                    _ => {
                        let f = |j: usize| src[j][c] + 1. - src[j][3];
                        let d1 = f(i + n + 1) - f(i - n - 1);
                        let d2 = f(i - n + 1) - f(i + n - 1);
                        let gx = d1 + d2 + 2. * (f(i + 1) - f(i - 1));
                        let gy = d1 - d2 + 2. * (f(i + n) - f(i - n));
                        a * (1. - amount * (gx * gx + gy * gy).sqrt()).max(0.).powi(2)
                    }
                }
                .clamp(0., a);
            }
            out[i] = q;
        }
    }
    out
}
