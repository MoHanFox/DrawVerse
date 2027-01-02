use super::*;
use paint_core::{Layer, Pixel};
use std::io::{Seek, SeekFrom};

fn len32(n: u64) -> Result<u32> {
    n.try_into()
        .map_err(|_| Error::Limit("PSD section exceeds 32-bit length"))
}
fn sample(out: &mut Vec<u8>, value: f32, bits: u16, color: bool) {
    let v = value.clamp(0., 1.);
    if bits == 32 {
        out.extend(v.to_be_bytes());
        return;
    }
    let v = if !color {
        v
    } else if v <= 0.0031308 {
        v * 12.92
    } else {
        1.055 * v.powf(1. / 2.4) - 0.055
    };
    if bits == 16 {
        out.extend(((v * 65535.).round() as u16).to_be_bytes())
    } else {
        out.push((v * 255.).round() as u8)
    }
}

// Interleave bounded bands on disk. Each source row is composed once; no
// document-sized merged image or all-layer RGBA allocation is needed.
fn planes(
    out: &mut (impl Write + Seek),
    bits: u16,
    w: u32,
    h: u32,
    merged: bool,
    token: &CancellationToken,
    row: impl Fn(u32) -> paint_core::Result<Vec<Pixel>> + Sync,
) -> Result<()> {
    use rayon::prelude::*;
    let order = if merged { [0, 1, 2, 3] } else { [3, 0, 1, 2] };
    let start = out.stream_position()?;
    let stride = u64::from(w) * u64::from(bits / 8);
    let prefix = if merged { 0 } else { 2 };
    let plane = stride * u64::from(h) + prefix;
    if !merged {
        for i in 0..4 {
            out.seek(SeekFrom::Start(start + i * plane))?;
            out.write_all(&[0, 0])?;
        }
    }
    let rows = (524288 / w.max(1)).max(1);
    for begin in (0..h).step_by(rows as usize) {
        check(token)?;
        let data = (begin..h.min(begin + rows))
            .into_par_iter()
            .map(|y| {
                let pixels = row(y)?;
                let mut channels =
                    std::array::from_fn::<_, 4, _>(|_| Vec::with_capacity(stride as usize));
                for p in pixels {
                    let v = p.components();
                    for (plane, c) in channels.iter_mut().zip(order) {
                        let value = if c == 3 {
                            v[3]
                        } else if v[3] > 0. {
                            v[c] / v[3]
                        } else {
                            0.
                        };
                        sample(plane, value, bits, c != 3);
                    }
                }
                Ok(channels)
            })
            .collect::<paint_core::Result<Vec<_>>>()?;
        for index in 0..4 {
            let mut bytes = Vec::with_capacity(data.len() * stride as usize);
            for channels in &data {
                bytes.extend_from_slice(&channels[index]);
            }
            out.seek(SeekFrom::Start(
                start + index as u64 * plane + prefix + u64::from(begin) * stride,
            ))?;
            out.write_all(&bytes)?;
        }
    }
    out.seek(SeekFrom::Start(start + 4 * plane))?;
    Ok(())
}

// PSD PackBits packets cannot cross scanlines. Long constant spans dominate
// sparse layers, while literal packets keep noisy brushwork bounded.
fn pack_row(mut src: &[u8], bytes: &mut Vec<u8>) {
    while !src.is_empty() {
        let mut n = 1;
        while n < src.len().min(128) && src[n] == src[0] {
            n += 1;
        }
        if n >= 3 {
            bytes.extend([(257 - n) as u8, src[0]]);
        } else {
            while n < src.len().min(128) {
                if n + 2 < src.len() && src[n] == src[n + 1] && src[n] == src[n + 2] {
                    break;
                }
                n += 1;
            }
            bytes.push((n - 1) as u8);
            bytes.extend_from_slice(&src[..n]);
        }
        src = &src[n..];
    }
}

fn sparse_planes(
    out: &mut impl Write,
    layer: &Layer,
    x: i64,
    y: i64,
    w: usize,
    h: usize,
    t: &CancellationToken,
) -> Result<[u32; 4]> {
    use rayon::prelude::*;
    let bands = (0..h / 64)
        .into_par_iter()
        .map(|band| -> Result<_> {
            check(t)?;
            let mut planes: [Vec<u8>; 4] = std::array::from_fn(|_| vec![0; 64 * w]);
            let ty = y.div_euclid(64) + band as i64;
            for tx in 0..w / 64 {
                let coord = paint_core::TileCoord::from_signed(
                    (x.div_euclid(64) + tx as i64) as i32,
                    ty as i32,
                );
                let Some(tile) = layer.tile(coord) else {
                    continue;
                };
                let pixels = tile.try_pixels()?;
                for (dy, row) in pixels.chunks_exact(64).enumerate() {
                    for (dx, p) in row.iter().enumerate() {
                        if p.alpha() == 0. {
                            continue;
                        }
                        let [r, g, b, a] = raster::straight8(p.components());
                        let i = dy * w + tx * 64 + dx;
                        planes[0][i] = a;
                        planes[1][i] = r;
                        planes[2][i] = g;
                        planes[3][i] = b;
                    }
                }
            }
            let mut packed: [(Vec<u8>, Vec<u8>); 4] = Default::default();
            for ((sizes, data), plane) in packed.iter_mut().zip(planes) {
                for row in plane.chunks_exact(w) {
                    let before = data.len();
                    pack_row(row, data);
                    let size = u16::try_from(data.len() - before).map_err(|_| invalid())?;
                    sizes.extend(size.to_be_bytes());
                }
            }
            Ok(packed)
        })
        .collect::<Result<Vec<_>>>()?;
    let mut lengths = [0; 4];
    for c in 0..4 {
        check(t)?;
        out.write_all(&[0, 1])?;
        for band in &bands {
            out.write_all(&band[c].0)?;
        }
        let mut len = 2 + 2 * h;
        for band in &bands {
            out.write_all(&band[c].1)?;
            len += band[c].1.len();
        }
        lengths[c] = len32(len as u64)?;
    }
    Ok(lengths)
}

pub(super) fn write_document(
    out: &mut (impl Write + Seek),
    s: &DocumentSnapshot,
    t: &CancellationToken,
    mut doc: WDoc,
    ranges: &[[u32; 9]],
    sources: &[(Option<&Layer>, Option<&Layer>)],
) -> Result<()> {
    check(t)?;
    let bits = s.bit_depth;
    // Use the codec for record metadata only. Its sample writer quantizes to
    // 8/16 bits, so supply empty planes and replace the lengths before writing.
    doc.rle = false;
    doc.composite = Some(Vec::new());
    let mut skeleton = write::write(&doc);
    let extra = records(&skeleton)?;
    if extra.len() != doc.layers.len()
        || sources.len() != extra.len()
        || ranges.len() != extra.len()
    {
        return Err(invalid());
    }
    let last = extra.last().ok_or_else(invalid)?.extra_at;
    let end = last + 4 + u32::from_be_bytes(skeleton[last..last + 4].try_into().unwrap()) as usize;
    let spans: Vec<_> = extra
        .into_iter()
        .map(|e| (e.extra_at, e.ranges_at))
        .collect();
    let mut offsets = Vec::new();
    let mut metadata = skeleton[42..44].to_vec();
    let mut from = 44;
    for ((layer, (extra, at)), a) in doc.layers.iter().zip(spans).zip(ranges) {
        let channels = 4 + usize::from(layer.mask.is_some());
        let start = extra - 12 - 6 * channels;
        offsets.push(metadata.len() + start + 2 - from);
        for index in 0..channels {
            let r = if index == 4 {
                layer.mask.as_ref().ok_or_else(invalid)?.rect
            } else {
                layer.rect
            };
            let n = 2 + u64::from(r.width()) * u64::from(r.height()) * u64::from(bits / 8);
            let pos = start + index * 6 + 2;
            skeleton[pos..pos + 4].copy_from_slice(&len32(n)?.to_be_bytes());
        }
        if a[1..].iter().any(|&v| v != 0) {
            let n = u32::from_be_bytes(skeleton[extra..extra + 4].try_into().unwrap());
            skeleton[extra..extra + 4].copy_from_slice(&(n + 32).to_be_bytes());
            metadata.extend_from_slice(&skeleton[from..at]);
            metadata.extend(32u32.to_be_bytes());
            for v in &a[1..] {
                let [p, q, r, b] = v.to_le_bytes();
                metadata.extend([p, q, 255 - r, 255 - b]);
            }
            from = at + 4;
        }
    }
    metadata.extend_from_slice(&skeleton[from..end]);
    skeleton[22..24].copy_from_slice(&bits.to_be_bytes());
    out.write_all(&skeleton[..34])?;
    let section = out.stream_position()?;
    out.write_all(&[0; 4])?;
    if bits != 8 {
        out.write_all(&[0; 8])?;
        out.write_all(if bits == 16 { b"8BIMLr16" } else { b"8BIMLr32" })?;
    }
    let info = out.stream_position()?;
    out.write_all(&[0; 4])?;
    out.write_all(&metadata)?;
    for ((layer, (source, mask)), offset) in doc.layers.iter().zip(sources).zip(offsets) {
        let r = layer.rect;
        let sparse = source.filter(|l| {
            bits == 8
                && !l.is_image()
                && l.white_extent() == (0, 0)
                && r.width() > 0
                && r.height() > 0
                && r.width() <= 30000
                && r.width() % 64 == 0
                && r.height() % 64 == 0
                && u64::from(r.width()) * u64::from(r.height()) <= 96 * 1024 * 1024
                && (i64::from(r.left) - i64::from(l.appearance().offset_x)) % 64 == 0
                && (i64::from(r.top) - i64::from(l.appearance().offset_y)) % 64 == 0
        });
        if let Some(l) = sparse {
            let a = l.appearance();
            let lengths = sparse_planes(
                out,
                l,
                i64::from(r.left) - i64::from(a.offset_x),
                i64::from(r.top) - i64::from(a.offset_y),
                r.width() as usize,
                r.height() as usize,
                t,
            )?;
            for (i, len) in lengths.into_iter().enumerate() {
                let at = offset + i * 6;
                metadata[at..at + 4].copy_from_slice(&len.to_be_bytes());
            }
        } else {
            planes(out, bits, r.width(), r.height(), false, t, |y| {
                let l = source.expect("nonempty raster has a source");
                let a = l.appearance();
                l.read_local_row(
                    i64::from(r.left) - i64::from(a.offset_x),
                    i64::from(r.top) + i64::from(y) - i64::from(a.offset_y),
                    r.width(),
                )
            })?;
        }
        if let (Some(m), Some(spec)) = (mask, &layer.mask) {
            out.write_all(&[0, 0])?;
            let mut row = Vec::new();
            for y in 0..spec.rect.height() {
                check(t)?;
                row.clear();
                for p in m.read_canvas_row(0, y, spec.rect.width())? {
                    sample(
                        &mut row,
                        1. - p.alpha() * m.properties().opacity,
                        bits,
                        false,
                    );
                }
                out.write_all(&row)?;
            }
        }
    }
    let end = out.stream_position()?;
    let raw = end - info - 4;
    let padded = raw.next_multiple_of(if bits == 8 { 2 } else { 4 });
    out.seek(SeekFrom::Start(section))?;
    out.write_all(&len32(padded + if bits == 8 { 8 } else { 20 })?.to_be_bytes())?;
    out.seek(SeekFrom::Start(info))?;
    out.write_all(&len32(padded)?.to_be_bytes())?;
    out.write_all(&metadata)?;
    out.seek(SeekFrom::Start(end))?;
    out.write_all(&[0; 4][..(padded - raw) as usize])?;
    if bits == 8 {
        out.write_all(&[0; 4])?
    }
    out.write_all(&[0, 0])?;
    planes(out, bits, s.width, s.height, true, t, |y| {
        s.read_row(0, y, s.width)
    })
}
