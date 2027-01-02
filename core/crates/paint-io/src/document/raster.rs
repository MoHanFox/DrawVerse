use crate::{check, dimensions, Error, ExportOptions, Format, Result};
use image::{
    DynamicImage, ExtendedColorType, GenericImageView, ImageDecoder, ImageEncoder, ImageFormat,
    ImageReader, Limits,
};
use paint_core::{
    Document, DocumentOptions, DocumentSnapshot, ImportedLayer, LayerProperties, Pixel, Tile,
    TileCoord,
};
use paint_task::CancellationToken;
use std::{
    collections::BTreeMap,
    io::{Cursor, Write},
};

pub(super) fn linear(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}
fn encoded(v: f32) -> u8 {
    // Use the exact transfer function at quantization boundaries. Everywhere
    // else the two endpoints of this interval already round to the same byte.
    const N: usize = 16384;
    static SRGB: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    let table = SRGB.get_or_init(|| (0..=N).map(|i| encode_exact(i as f32 / N as f32)).collect());
    let i = (v.clamp(0., 1.) * N as f32) as usize;
    if i == N || table[i] == table[i + 1] {
        table[i]
    } else {
        encode_exact(v)
    }
}

fn encode_exact(v: f32) -> u8 {
    let v = v.clamp(0., 1.);
    let v = if v <= 0.0031308 {
        12.92 * v
    } else {
        1.055 * v.powf(1. / 2.4) - 0.055
    };
    (v * 255.).round() as u8
}
pub(crate) fn straight8(p: [f32; 4]) -> [u8; 4] {
    if p[3] <= 0. {
        return [0; 4];
    }
    [
        encoded(p[0] / p[3]),
        encoded(p[1] / p[3]),
        encoded(p[2] / p[3]),
        (p[3] * 255.).round() as u8,
    ]
}

pub(crate) fn decode_image(bytes: &[u8], token: &CancellationToken) -> Result<DynamicImage> {
    check(token)?;
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let format = reader
        .format()
        .ok_or(Error::Invalid("unknown file signature"))?;
    if !matches!(
        format,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP
    ) {
        return Err(Error::Unsupported("image format".into()));
    }
    // Animated files cannot be imported as a silently flattened first frame.
    if format == ImageFormat::WebP
        && image::codecs::webp::WebPDecoder::new(Cursor::new(bytes))?.has_animation()
    {
        return Err(Error::Unsupported("animated WebP".into()));
    }
    if format == ImageFormat::Png {
        let mut offset = 8usize;
        let mut gamma = None;
        let mut chromaticities = None;
        let mut srgb = false;
        while offset.checked_add(12).is_some_and(|end| end <= bytes.len()) {
            let count = u32::from_be_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize;
            if &bytes[offset + 4..offset + 8] == b"acTL" {
                return Err(Error::Unsupported("animated PNG".into()));
            }
            if count == 4 && offset + 16 <= bytes.len() && &bytes[offset + 4..offset + 8] == b"gAMA"
            {
                gamma = Some(u32::from_be_bytes(
                    bytes[offset + 8..offset + 12].try_into().unwrap(),
                ));
            }
            if count == 32
                && offset + 44 <= bytes.len()
                && &bytes[offset + 4..offset + 8] == b"cHRM"
            {
                chromaticities = Some(
                    bytes[offset + 8..offset + 40]
                        .chunks_exact(4)
                        .map(|v| u32::from_be_bytes(v.try_into().unwrap()))
                        .collect::<Vec<_>>(),
                );
            }
            if &bytes[offset + 4..offset + 8] == b"sRGB" {
                srgb = true;
            }
            offset = offset
                .checked_add(count)
                .and_then(|v| v.checked_add(12))
                .ok_or(Error::Invalid("PNG chunk length"))?;
        }
        if !srgb
            && (gamma.is_some_and(|g| g != 45455)
                || chromaticities
                    .is_some_and(|c| c != [31270, 32900, 64000, 33000, 30000, 60000, 15000, 6000]))
        {
            return Err(Error::Unsupported(
                "non-sRGB PNG gamma/chromaticities require color management".into(),
            ));
        }
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(crate::MAX_EDGE);
    limits.max_image_height = Some(crate::MAX_EDGE);
    limits.max_alloc = Some(crate::MAX_INPUT);
    reader.limits(limits);
    let mut decoder = reader.into_decoder()?;
    let (w, h) = decoder.dimensions();
    dimensions(w, h)?;
    if decoder.icc_profile()?.is_some() {
        return Err(Error::Unsupported(
            "embedded ICC requires the color-management module".into(),
        ));
    }
    let orientation = decoder.orientation()?;
    check(token)?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    check(token)?;
    Ok(image)
}
fn rgba(image: &DynamicImage, x: u32, y: u32) -> [f32; 4] {
    let p = match image {
        DynamicImage::ImageRgba32F(i) => i.get_pixel(x, y).0,
        DynamicImage::ImageRgba16(i) => i.get_pixel(x, y).0.map(|v| f32::from(v) / 65535.),
        DynamicImage::ImageRgb16(i) => {
            let p = i.get_pixel(x, y).0;
            [
                f32::from(p[0]) / 65535.,
                f32::from(p[1]) / 65535.,
                f32::from(p[2]) / 65535.,
                1.,
            ]
        }
        DynamicImage::ImageLuma16(i) => {
            let v = f32::from(i.get_pixel(x, y).0[0]) / 65535.;
            [v, v, v, 1.]
        }
        DynamicImage::ImageLumaA16(i) => {
            let p = i.get_pixel(x, y).0;
            let v = f32::from(p[0]) / 65535.;
            [v, v, v, f32::from(p[1]) / 65535.]
        }
        _ => {
            static LINEAR: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
            let table = LINEAR.get_or_init(|| std::array::from_fn(|i| linear(i as f32 / 255.)));
            let [r, g, b, a] = image.get_pixel(x, y).0;
            return [
                table[r as usize],
                table[g as usize],
                table[b as usize],
                f32::from(a) / 255.,
            ];
        }
    };
    [linear(p[0]), linear(p[1]), linear(p[2]), p[3]]
}
pub(crate) struct Placement {
    pub name: String,
    pub properties: LayerProperties,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}
pub(crate) fn stage(
    image: &DynamicImage,
    placement: Placement,
    total: &mut usize,
    token: &CancellationToken,
) -> Result<ImportedLayer> {
    stage_local(image, placement, total, token, None)
}
pub(crate) fn stage_local(
    image: &DynamicImage,
    placement: Placement,
    total: &mut usize,
    token: &CancellationToken,
    local: Option<(i32, i32)>,
) -> Result<ImportedLayer> {
    stage_local_with_white(image, placement, total, token, local, (0, 0))
}
pub(crate) fn stage_local_with_white(
    image: &DynamicImage,
    placement: Placement,
    total: &mut usize,
    token: &CancellationToken,
    local: Option<(i32, i32)>,
    white: (u32, u32),
) -> Result<ImportedLayer> {
    let mut tiles = BTreeMap::new();
    let (x, y) = local.unwrap_or((placement.x, placement.y));
    let (ox, oy) = (i64::from(x), i64::from(y));
    let (ex, ey) = (
        ox + i64::from(image.width()),
        oy + i64::from(image.height()),
    );
    // Native PNG layers can be mostly transparent. Split them into tile
    // bands and skip empty spans before converting sRGB to linear light.
    if let Some(rgba) = image
        .as_rgba8()
        .filter(|_| local.is_some() && white == (0, 0))
    {
        use rayon::prelude::*;
        let limit = 2 * i64::from(paint_core::MAX_DIMENSION);
        let lut: [f32; 256] = std::array::from_fn(|i| linear(i as f32 / 255.));
        let rows = (oy.div_euclid(64)..=(ey - 1).div_euclid(64))
            .into_par_iter()
            .map(|ty| -> Result<_> {
                check(token)?;
                let mut row = Vec::new();
                for tx in ox.div_euclid(64)..=(ex - 1).div_euclid(64) {
                    let mut data = None;
                    let x = ox.max(tx * 64);
                    let end = ex.min(tx * 64 + 64);
                    for y in oy.max(ty * 64)..ey.min(ty * 64 + 64) {
                        let start =
                            ((y - oy) as usize * image.width() as usize + (x - ox) as usize) * 4;
                        let span = &rgba.as_raw()[start..start + (end - x) as usize * 4];
                        if span.chunks_exact(4).all(|p| p[3] == 0) {
                            continue;
                        }
                        let pixels = data.get_or_insert_with(|| vec![Pixel::TRANSPARENT; 4096]);
                        for (dx, p) in span.chunks_exact(4).enumerate() {
                            if p[3] == 0 {
                                continue;
                            }
                            if (x + dx as i64).abs() >= limit || y.abs() >= limit {
                                return Err(Error::Unsupported(
                                    "nontransparent layer content outside canvas".into(),
                                ));
                            }
                            pixels[((y - ty * 64) * 64 + x - tx * 64) as usize + dx] =
                                Pixel::from_straight([
                                    lut[p[0] as usize],
                                    lut[p[1] as usize],
                                    lut[p[2] as usize],
                                    p[3] as f32 / 255.,
                                ])?;
                        }
                    }
                    if let Some(pixels) = data {
                        row.push((
                            TileCoord::from_signed(tx as i32, ty as i32),
                            Tile::from_pixels(pixels)?,
                        ));
                    }
                }
                Ok(row)
            })
            .collect::<Result<Vec<_>>>()?;
        tiles.extend(rows.into_iter().flatten());
        *total += tiles.len();
        if *total > 1_000_000 {
            return Err(Error::Limit("logical document tile limit"));
        }
        return Ok(ImportedLayer {
            name: placement.name,
            properties: placement.properties,
            tiles,
        });
    }
    for ty in oy.div_euclid(64)..=(ey - 1).div_euclid(64) {
        for tx in ox.div_euclid(64)..=(ex - 1).div_euclid(64) {
            check(token)?;
            let mut data: Option<Vec<Pixel>> = None;
            for py in oy.max(ty * 64)..ey.min(ty * 64 + 64) {
                for px in ox.max(tx * 64)..ex.min(tx * 64 + 64) {
                    let color = rgba(image, (px - ox) as u32, (py - oy) as u32);
                    if color[3] == 0. && white == (0, 0) {
                        continue;
                    }
                    if (local.is_none()
                        && (px < 0
                            || py < 0
                            || px >= i64::from(placement.width)
                            || py >= i64::from(placement.height)))
                        || px.abs() >= 2 * i64::from(paint_core::MAX_DIMENSION)
                        || py.abs() >= 2 * i64::from(paint_core::MAX_DIMENSION)
                    {
                        return Err(Error::Unsupported(
                            "nontransparent layer content outside canvas".into(),
                        ));
                    }

                    if data.is_none() {
                        *total += 1;
                        if *total > 1_000_000 {
                            return Err(Error::Limit("logical document tile limit"));
                        }
                        let mut values = vec![Pixel::TRANSPARENT; 4096];
                        if white != (0, 0) && tx >= 0 && ty >= 0 {
                            let w = (i64::from(white.0) - tx * 64).clamp(0, 64) as usize;
                            let h = (i64::from(white.1) - ty * 64).clamp(0, 64) as usize;
                            for row in values.chunks_exact_mut(64).take(h) {
                                row[..w].fill(Pixel::WHITE);
                            }
                        }
                        data = Some(values);
                    }
                    data.as_mut().unwrap()[((py - ty * 64) * 64 + px - tx * 64) as usize] =
                        Pixel::from_straight(color)?;
                }
            }
            if let Some(values) = data {
                tiles.insert(
                    TileCoord::from_signed(tx as i32, ty as i32),
                    Tile::from_pixels(values)?,
                );
            }
        }
    }
    Ok(ImportedLayer {
        name: placement.name,
        properties: placement.properties,
        tiles,
    })
}
pub(crate) fn decode_document(
    bytes: &[u8],
    token: &CancellationToken,
    options: DocumentOptions,
    storage: std::sync::Arc<paint_storage::ScratchSpace>,
) -> Result<Document> {
    let image = decode_image(bytes, token)?;
    let (w, h) = image.dimensions();
    let layer = stage(
        &image,
        Placement {
            name: "Imported image".into(),
            properties: LayerProperties::default(),
            x: 0,
            y: 0,
            width: w,
            height: h,
        },
        &mut 0,
        token,
    )?;
    let mut document = Document::from_import_with_storage(w, h, vec![layer], 0, options, storage)?;
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        let mut at = 8usize;
        while at + 12 <= bytes.len() {
            let n = u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
            let Some(end) = at.checked_add(n).and_then(|v| v.checked_add(12)) else {
                break;
            };
            if end > bytes.len() {
                break;
            }
            if n == 9 && &bytes[at + 4..at + 8] == b"pHYs" && bytes[at + 16] == 1 {
                let ppm = u32::from_be_bytes(bytes[at + 8..at + 12].try_into().unwrap());
                let dpi = (f64::from(ppm) * 0.0254).round() as u32;
                if (1..=12000).contains(&dpi) {
                    document.initialize_dpi(dpi)?;
                }
                break;
            }
            at = end;
        }
    }
    Ok(document)
}
pub(crate) fn png(writer: impl Write, bytes: &[u8], w: u32, h: u32) -> Result<()> {
    image::codecs::png::PngEncoder::new(writer).write_image(
        bytes,
        w,
        h,
        ExtendedColorType::Rgba8,
    )?;
    Ok(())
}
pub(crate) fn merged(snapshot: &DocumentSnapshot, token: &CancellationToken) -> Result<Vec<u8>> {
    use rayon::prelude::*;
    let stride = snapshot.width as usize * 4;
    let mut bytes = vec![0; stride * snapshot.height as usize];
    let render = |(y, row): (usize, &mut [u8])| -> Result<()> {
        check(token)?;
        for (out, pixel) in
            row.chunks_exact_mut(4)
                .zip(snapshot.read_row(0, y as u32, snapshot.width)?)
        {
            out.copy_from_slice(&straight8(pixel.components()));
        }
        Ok(())
    };
    if bytes.len() >= 4 * 1024 * 1024 {
        bytes
            .par_chunks_mut(stride)
            .enumerate()
            .with_min_len(16)
            .try_for_each(render)?;
    } else {
        bytes.chunks_mut(stride).enumerate().try_for_each(render)?;
    }
    Ok(bytes)
}
pub(crate) fn encode_snapshot(
    writer: impl Write,
    snapshot: &DocumentSnapshot,
    options: ExportOptions,
    token: &CancellationToken,
) -> Result<()> {
    check(token)?;
    match options.format {
        Format::Png | Format::WebP => {
            let bytes = merged(snapshot, token)?;
            if options.format == Format::Png {
                let mut encoded = Vec::new();
                png(&mut encoded, &bytes, snapshot.width, snapshot.height)?;
                let ppm = (f64::from(snapshot.dpi) / 0.0254).round() as u32;
                let mut payload = Vec::from(&b"pHYs"[..]);
                payload.extend(ppm.to_be_bytes());
                payload.extend(ppm.to_be_bytes());
                payload.push(1);
                let mut crc = 0xffffffffu32;
                for byte in &payload {
                    crc ^= u32::from(*byte);
                    for _ in 0..8 {
                        crc = (crc >> 1) ^ if crc & 1 != 0 { 0xedb88320 } else { 0 };
                    }
                }
                let mut writer = writer;
                writer.write_all(&encoded[..33])?;
                writer.write_all(&9u32.to_be_bytes())?;
                writer.write_all(&payload)?;
                writer.write_all(&(!crc).to_be_bytes())?;
                writer.write_all(&encoded[33..])?;
            } else {
                image::codecs::webp::WebPEncoder::new_lossless(writer).encode(
                    &bytes,
                    snapshot.width,
                    snapshot.height,
                    ExtendedColorType::Rgba8,
                )?;
            }
        }
        Format::Jpeg => {
            // Flatten in linear space, before gamma encoding; transparent black is not a matte.
            let mut rgb = Vec::with_capacity(
                (u64::from(snapshot.width) * u64::from(snapshot.height) * 3) as usize,
            );
            for y in 0..snapshot.height {
                check(token)?;
                for pixel in snapshot.read_row(0, y, snapshot.width)? {
                    let p = pixel.components();
                    for (c, bg) in p[..3].iter().zip(options.background) {
                        rgb.push(encoded(c + bg * (1. - p[3])));
                    }
                }
            }
            image::codecs::jpeg::JpegEncoder::new_with_quality(writer, options.quality).encode(
                &rgb,
                snapshot.width,
                snapshot.height,
                ExtendedColorType::Rgb8,
            )?;
        }
        Format::OpenRaster | Format::Psd => unreachable!(),
    }
    check(token)?;
    Ok(())
}
