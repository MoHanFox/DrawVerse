use super::*;
use paint_core::{LOCK_ALL, LOCK_POSITION, LOCK_TRANSPARENCY};

pub(super) fn blend_flags(e: &mut Extra) {
    if let Some(data) = e.tags.get(b"brst") {
        for channel in data.chunks_exact(4) {
            let i = u32::from_be_bytes(channel.try_into().unwrap());
            if i < 3 {
                e.advanced[0] |= 1 << i;
            }
        }
    }
    if let Some(&k) = e.tags.get(b"knko").and_then(|v| v.first()) {
        e.advanced[0] = (e.advanced[0] & !24) | u32::from(k.min(2)) << 3;
    }
}
pub(super) fn locks(l: &effectcraft_psd::Layer, e: &Extra) -> u32 {
    let n = e
        .tags
        .get(b"lspf")
        .and_then(|v| v.get(..4))
        .map_or(0, |b| u32::from_be_bytes(b.try_into().unwrap()));
    if n & 7 == 7 {
        return LOCK_ALL;
    }
    u32::from(l.protect_transparency || n & 1 != 0) * LOCK_TRANSPARENCY
        | u32::from(n & 4 != 0) * LOCK_POSITION
        | u32::from(n & 2 != 0) * LOCK_ALL
}
pub(super) fn write_flags(w: &mut WLayer, flags: u32, locks: u32) {
    let channels: Vec<_> = (0u32..3)
        .filter(|i| flags & (1 << i) != 0)
        .flat_map(u32::to_be_bytes)
        .collect();
    if !channels.is_empty() {
        w.blocks.push((*b"brst", channels));
    }
    let n = if locks & LOCK_ALL != 0 {
        7u32
    } else {
        u32::from(locks & LOCK_TRANSPARENCY != 0) | u32::from(locks & LOCK_POSITION != 0) * 4
    };
    if n != 0 {
        w.blocks.push((*b"lspf", n.to_be_bytes().to_vec()));
    }
}
fn tint(h: f64, s: f64) -> [f64; 3] {
    [0., 8., 4.].map(|off| {
        let k = (h / 30. + off).rem_euclid(12.);
        0.5 - 0.5 * s * (k - 3.).min(9. - k).clamp(-1., 1.)
    })
}
pub(super) fn tint_rgb(v: &Value) -> [f64; 3] {
    tint(
        v["hue"].as_f64().unwrap_or(0.),
        v["saturation"].as_f64().unwrap_or(0.) / 100.,
    )
}
fn field<'a>(b: &'a [u8], key: &[u8]) -> Option<&'a [u8]> {
    let i = b.windows(key.len()).position(|w| w == key)?;
    b.get(i + key.len()..)
}
pub(super) fn black_white(b: &[u8], lut: &mut [[f32; 4]]) -> Value {
    let mut tones = Vec::new();
    for (i, (key, anchor)) in [
        ("Rd  long", 49.84),
        ("Yllwlong", 96.76),
        ("Grn long", 86.25),
        ("Cyn long", 90.53),
        ("Bl  long", 29.79),
        ("Mgntlong", 57.02),
    ]
    .into_iter()
    .enumerate()
    {
        let n = field(b, key.as_bytes())
            .and_then(|v| v.get(..4))
            .map_or([51, 92, 75, 83, 32, 58][i], |v| {
                i32::from_be_bytes(v.try_into().unwrap())
            });
        tones.push(n);
        lut[i / 3][i % 3] = (n as f32 - anchor) * 0.01;
    }
    let enabled = field(b, b"useTintbool").and_then(|v| v.first()) == Some(&1);
    let rgb = [b"Rd  doub", b"Grn doub", b"Bl  doub"].map(|k| {
        field(b, k)
            .and_then(|v| v.get(..8))
            .map_or(0., |v| f64::from_be_bytes(v.try_into().unwrap()) / 255.)
    });
    let [r, g, blue] = rgb;
    let max = r.max(g).max(blue);
    let min = r.min(g).min(blue);
    let d = max - min;
    let h = if d == 0. {
        0.
    } else if max == r {
        (g - blue) / d
    } else if max == g {
        2. + (blue - r) / d
    } else {
        4. + (r - g) / d
    };
    let hue = (h * 60.).rem_euclid(360.).round() as i32 % 360;
    let sat = if d == 0. {
        0.
    } else {
        (d / (1. - (max + min - 1.).abs())).clamp(0., 1.)
    };
    lut[2] = [0.; 4];
    if enabled {
        for (a, v) in lut[2].iter_mut().zip(tint(hue as f64, sat)) {
            *a = (2. * v - 1.) as f32;
        }
    }
    json!({"tones":tones,"colorize":enabled,"hue":hue,"saturation":(sat*100.).round()})
}
pub(super) fn curve_controls(lut: &[[f32; 4]]) -> Value {
    let curves: Vec<_> = std::iter::once(vec![[0., 0.], [1., 1.]])
        .chain((0..3).map(|c| {
            (0..=16)
                .map(|i| [i as f32 / 16., lut[i * 256][c]])
                .collect()
        }))
        .collect();
    json!({"curves":curves,"modes":[[],[],[],[]]})
}
pub(super) fn convert(l: &effectcraft_psd::Layer, e: &Extra, lut: &mut [[f32; 4]]) -> Result<bool> {
    use effectcraft_psd::Adjustment as A;
    let transform: Box<dyn Fn(f64) -> f64> = match &l.adjustment {
        Some(A::Exposure {
            exposure,
            offset,
            gamma,
        }) if *gamma > 0. => {
            Box::new(move |x| (x * exposure.exp2() + offset).max(0.).powf(1. / gamma))
        }
        Some(A::BrightnessContrast {
            brightness,
            contrast,
            ..
        }) => Box::new(move |x| (x - 0.5) * (1. + contrast / 100.) + 0.5 + brightness / 255.),
        _ if e.tags.contains_key(b"thrs") => {
            let n = word(&mut &e.tags[b"thrs"][..])? as f64 / 255.;
            Box::new(move |x| if x >= n { 1. } else { 0. })
        }
        _ if e.tags.contains_key(b"post") => {
            let n = word(&mut &e.tags[b"post"][..])?.max(2) as f64 - 1.;
            Box::new(move |x| (x * n).round() / n)
        }
        _ => return Ok(false),
    };
    for row in lut {
        let y = transform(row[0] as f64).clamp(0., 1.) as f32;
        row[..3].fill(y);
    }
    Ok(true)
}
