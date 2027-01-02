//! Decode RGB8 PackBits and RGB16 ZIP-predicted planes directly into sparse, linear tiles.
use super::*;
use paint_core::{Pixel, Tile, TileCoord};
use rayon::prelude::*;
use std::sync::OnceLock;

pub(super) fn decode(
    bytes: &[u8],
    rgb8: bool,
    l: &effectcraft_psd::Layer,
    out: &mut ImportedLayer,
    t: &CancellationToken,
) -> Result<bool> {
    let r = l.rect;
    let (w, h) = (r.width() as usize, r.height() as usize);
    let (x, y) = (r.left as i64, r.top as i64);
    let limit = 2 * i64::from(paint_core::MAX_DIMENSION);
    if w == 0
        || h == 0
        || w.saturating_mul(h) > (if rgb8 { 96 } else { 32 }) * 1024 * 1024
        || x <= -limit
        || y <= -limit
        || x + w as i64 > limit
        || y + h as i64 > limit
    {
        return Ok(false);
    }
    let mut inputs = Vec::new();
    for id in [0, 1, 2, -1] {
        let mut channels = l.channels.iter().filter(|c| c.id == id);
        let Some(c) = channels.next() else {
            if id == -1 {
                break;
            }
            return Ok(false);
        };
        if channels.next().is_some() {
            return Ok(false);
        }
        let slice = bytes
            .get(c.offset..)
            .and_then(|s| s.get(..c.len))
            .ok_or_else(invalid)?;
        let Some(stream) = slice.strip_prefix(&[0, if rgb8 { 1 } else { 3 }]) else {
            return Ok(false);
        };
        inputs.push(stream);
    }
    let planes = inputs
        .into_par_iter()
        .map(|stream| -> Result<_> {
            check(t)?;
            if rgb8 {
                let lengths = stream.get(..2 * h).ok_or_else(invalid)?;
                let mut offset = 2 * h;
                let rows = lengths
                    .chunks_exact(2)
                    .map(|len| {
                        let start = offset;
                        offset += u16::from_be_bytes([len[0], len[1]]) as usize;
                        stream.get(start..offset).ok_or_else(invalid)
                    })
                    .collect::<Result<Vec<_>>>()?;
                let mut raw = vec![0u8; w * h];
                raw.par_chunks_exact_mut(w)
                    .zip(rows)
                    .with_min_len(32)
                    .try_for_each(|(dst, mut src)| -> Result<()> {
                        check(t)?;
                        let mut pos = 0;
                        while let Some((&op, rest)) = src.split_first() {
                            src = rest;
                            if op == 128 {
                                continue;
                            }
                            let count = if op < 128 {
                                op as usize + 1
                            } else {
                                257 - op as usize
                            };
                            let run = dst.get_mut(pos..pos + count).ok_or_else(invalid)?;
                            if op < 128 {
                                run.copy_from_slice(take(&mut src, count)?);
                            } else {
                                run.fill(take(&mut src, 1)?[0]);
                            }
                            pos += count;
                        }
                        if pos != w {
                            return Err(invalid());
                        }
                        Ok(())
                    })?;
                return Ok(raw);
            }
            let mut raw = vec![0u8; 2 * w * h + 1];
            let mut decoder = flate2::Decompress::new(true);
            let status = decoder
                .decompress(stream, &mut raw, flate2::FlushDecompress::Finish)
                .map_err(|_| invalid())?;
            if status != flate2::Status::StreamEnd || decoder.total_out() != (2 * w * h) as u64 {
                return Err(invalid());
            }
            raw.truncate(2 * w * h);
            // Each row starts with an absolute value followed by wrapping deltas.
            raw.par_chunks_exact_mut(w * 2)
                .with_min_len(32)
                .for_each(|row| {
                    let mut v = 0u16;
                    for pair in row.chunks_exact_mut(2) {
                        v = v.wrapping_add(u16::from_be_bytes([pair[0], pair[1]]));
                        pair.copy_from_slice(&v.to_ne_bytes());
                    }
                });
            Ok(raw)
        })
        .collect::<Result<Vec<_>>>()?;
    static LUT: OnceLock<Vec<f32>> = OnceLock::new();
    let lut = LUT.get_or_init(|| {
        (0..=65535)
            .map(|i| raster::linear(i as f32 / 65535.))
            .collect()
    });
    let read = |c: usize, i: usize| {
        if rgb8 {
            u16::from(planes[c][i]) * 257
        } else {
            u16::from_ne_bytes([planes[c][2 * i], planes[c][2 * i + 1]])
        }
    };
    let rows = (y.div_euclid(64)..=(y + h as i64 - 1).div_euclid(64))
        .into_par_iter()
        .map(|ty| -> Result<_> {
            check(t)?;
            let mut tiles = Vec::new();
            for tx in x.div_euclid(64)..=(x + w as i64 - 1).div_euclid(64) {
                let mut data = None;
                for py in y.max(ty * 64)..(y + h as i64).min(ty * 64 + 64) {
                    for px in x.max(tx * 64)..(x + w as i64).min(tx * 64 + 64) {
                        let i = (py - y) as usize * w + (px - x) as usize;
                        let alpha = if planes.len() == 4 { read(3, i) } else { 65535 };
                        if alpha == 0 {
                            continue;
                        }
                        let values = data.get_or_insert_with(|| vec![Pixel::TRANSPARENT; 4096]);
                        let color = |c| lut[read(c, i) as usize];
                        values[((py - ty * 64) * 64 + px - tx * 64) as usize] =
                            Pixel::from_straight([
                                color(0),
                                color(1),
                                color(2),
                                alpha as f32 / 65535.,
                            ])?;
                    }
                }
                if let Some(values) = data {
                    tiles.push((
                        TileCoord::from_signed(tx as i32, ty as i32),
                        Tile::from_pixels(values)?,
                    ));
                }
            }
            Ok(tiles)
        })
        .collect::<Result<Vec<_>>>()?;
    out.tiles.extend(rows.into_iter().flatten());
    Ok(true)
}
