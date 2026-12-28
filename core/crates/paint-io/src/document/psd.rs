use super::raster;
use crate::{Error, MAX_PIXELS, Result, check, dimensions};
use effectcraft_psd::{
    Node, Psd, Rect,
    write::{self, WDoc, WLayer, WMask},
};
use paint_core::{
    Adjustment, BlendMode, Document, DocumentSnapshot, ImportedLayer, LayerAppearance,
    LayerProperties,
};
use paint_task::CancellationToken;
use serde_json::{Value, json};
use std::{collections::BTreeMap, io::Write, sync::Arc};

const KEYS: [&[u8; 4]; 28] = [
    b"norm", b"diss", b"dark", b"mul ", b"idiv", b"lbrn", b"dkCl", b"lite", b"scrn", b"div ",
    b"lddg", b"lgCl", b"over", b"sLit", b"hLit", b"vLit", b"lLit", b"pLit", b"hMix", b"diff",
    b"smud", b"fsub", b"fdiv", b"hue ", b"sat ", b"colr", b"lum ", b"pass",
];
fn invalid() -> Error {
    Error::Invalid("invalid PSD layer record")
}
fn codec(e: effectcraft_psd::Error) -> Error {
    Error::Codec(e.to_string())
}
fn take<'a>(b: &mut &'a [u8], n: usize) -> Result<&'a [u8]> {
    let (a, r) = b.split_at_checked(n).ok_or_else(invalid)?;
    *b = r;
    Ok(a)
}
fn word(b: &mut &[u8]) -> Result<u16> {
    Ok(u16::from_be_bytes(
        take(b, 2)?.try_into().map_err(|_| invalid())?,
    ))
}
fn block<'a>(b: &mut &'a [u8]) -> Result<&'a [u8]> {
    let n = u32::from_be_bytes(take(b, 4)?.try_into().map_err(|_| invalid())?);
    take(b, n as usize)
}
#[derive(Default)]
struct Extra<'a> {
    advanced: [u32; 9],
    tags: BTreeMap<[u8; 4], &'a [u8]>,
    ranges_at: usize,
    extra_at: usize,
}
fn records(data: &[u8]) -> Result<Vec<Extra<'_>>> {
    let mut b = data.get(26..).ok_or_else(invalid)?;
    block(&mut b)?;
    block(&mut b)?;
    let mut lm = block(&mut b)?;
    if lm.is_empty() {
        return Ok(vec![]);
    }
    let mut li = block(&mut lm)?;
    if li.is_empty() {
        return Ok(vec![]);
    }
    let n = (word(&mut li)? as i16).unsigned_abs();
    if n > 4096 {
        return Err(Error::Limit("PSD layer count"));
    }
    let mut result = Vec::new();
    for _ in 0..n {
        take(&mut li, 16)?;
        let count = word(&mut li)? as usize;
        take(&mut li, 6 * count + 12)?;
        let mut e = Extra {
            extra_at: li.as_ptr() as usize - data.as_ptr() as usize,
            ..Default::default()
        };
        let mut x = block(&mut li)?;
        block(&mut x)?;
        e.ranges_at = x.as_ptr() as usize - data.as_ptr() as usize;
        for (v, r) in e.advanced[1..]
            .iter_mut()
            .zip(block(&mut x)?.chunks_exact(4))
        {
            *v = u32::from_le_bytes([r[0], r[1], 255 - r[2], 255 - r[3]]);
        }
        let len = usize::from(*x.first().ok_or_else(invalid)?) + 1;
        take(&mut x, len.next_multiple_of(4))?;
        while x.len() >= 12 {
            if take(&mut x, 4)? != b"8BIM" {
                break;
            }
            let key = take(&mut x, 4)?.try_into().map_err(|_| invalid())?;
            let val = block(&mut x)?;
            e.tags.insert(key, val);
            if val.len() % 2 == 1 && x.first() == Some(&0) {
                take(&mut x, 1)?;
            }
        }
        if let Some(f) = e.tags.get(b"dvBF").and_then(|v| v.first()) {
            e.advanced[0] = u32::from(*f) & 63;
        }
        if e.tags.get(b"clbl").and_then(|v| v.first()) == Some(&0) {
            e.advanced[0] |= 32;
        }
        if e.tags.get(b"knko").and_then(|v| v.first()) == Some(&1) && e.advanced[0] & 24 == 0 {
            e.advanced[0] |= 8;
        }
        if let Some(v) = e.tags.get(b"brst") {
            for (i, p) in v.chunks_exact(4).take(3).enumerate() {
                if p == [0, 0, 0, 0] {
                    e.advanced[0] |= 1 << i;
                }
            }
        }
        result.push(e);
    }
    Ok(result)
}
fn filters(layer: &paint_core::Layer) -> Result<Vec<([u8; 4], Vec<u8>)>> {
    let Some(f) = layer.adjustment_filter() else {
        return Ok(vec![]);
    };
    let v: Value = serde_json::from_str(layer.filter_controls()).unwrap_or(Value::Null);
    let mut blocks = vec![];
    let mut data = vec![];
    match f.kind {
        0 => {
            data.extend([0, 0, 1, 0, 0, 0, 15]);
            for c in 0..4 {
                let pts = v["curves"][c]
                    .as_array()
                    .filter(|a| (2..=19).contains(&a.len()));
                if let Some(pts) = pts {
                    data.extend((pts.len() as u16).to_be_bytes());
                    for p in pts {
                        for k in [1, 0] {
                            data.extend(
                                ((p[k].as_f64().unwrap_or(0.) * 255.).round() as u16).to_be_bytes(),
                            );
                        }
                    }
                } else {
                    data.extend([0, 2, 0, 0, 0, 0, 0, 255, 0, 255]);
                }
            }
            blocks.push((*b"curv", data));
        }
        1 => {
            let t = &v["levels"];
            let n = |i: usize, d: f64| t[i].as_f64().unwrap_or(d);
            blocks.push(write::levels_block(
                n(0, 0.) as i16,
                n(1, 255.) as i16,
                n(3, 0.) as i16,
                n(4, 255.) as i16,
                n(2, 1.),
            ));
        }
        2 => {
            let [h, s, l, c] = f.parameters;
            let mut b = write::hue_sat_block(
                (h * 360.).round() as i16,
                (s * 100.).round() as i16,
                (l * 100.).round() as i16,
            );
            if c != 0. {
                b.1[2] = 1;
                b.1.copy_within(10..16, 4);
                b.1[10..16].fill(0);
            }
            blocks.push(b);
        }
        11 => {
            for i in 0..9 {
                data.extend(((f.lut[i / 3][i % 3] / 0.0075).round() as i16).to_be_bytes());
            }
            data.extend([u8::from(f.parameters[1] != 0.), 0]);
            blocks.push((*b"blnc", data));
        }
        12 => {
            use effectcraft_psd::{DValue, Descriptor};
            let mut desc = Descriptor::new("BanW");
            for (i, k) in ["Rd  ", "Yllw", "Grn ", "Cyn ", "Bl  ", "Mgnt"]
                .iter()
                .enumerate()
            {
                desc = desc.with(
                    k,
                    DValue::Integer(v["tones"][i].as_i64().unwrap_or(0) as i32),
                );
            }
            desc = desc.with(
                "useTint",
                DValue::Bool(v["colorize"].as_bool().unwrap_or(false)),
            );
            data.extend(16u32.to_be_bytes());
            effectcraft_psd::descriptor::write_descriptor(&mut data, &desc);
            blocks.push((*b"blwh", data));
        }
        _ => return Err(Error::Unsupported("PSD adjustment".into())),
    }
    let mut meta =
        serde_json::to_vec(&json!([f.kind, f.parameters, f.lut, v])).map_err(|_| invalid())?;
    if meta.len() % 2 != 0 {
        meta.push(b' ')
    }
    blocks.push((*b"dvAd", meta));
    Ok(blocks)
}
fn adjustment(l: &effectcraft_psd::Layer, e: &Extra) -> Result<Option<(Adjustment, String)>> {
    if let Some(b) = e.tags.get(b"dvAd") {
        if b.len() > 2 * 1024 * 1024 {
            return Err(Error::Limit("PSD filter"));
        }
        let (kind, parameters, lut, controls): (u32, [f32; 4], Vec<[f32; 4]>, Value) =
            serde_json::from_slice(b).map_err(|_| invalid())?;
        return Ok(Some((
            Adjustment {
                kind,
                parameters,
                lut,
            },
            controls.to_string(),
        )));
    }
    use effectcraft_psd::Adjustment as A;
    let mut lut: Vec<_> = (0..=4096)
        .map(|i| {
            let x = i as f32 / 4096.;
            [x, x, x, 1.]
        })
        .collect();
    let mut parameters = [0.; 4];
    let (kind, v) = if let Some(bytes) = e.tags.get(b"blnc") {
        let mut b = *bytes;
        let mut tones = vec![];
        for i in 0..9 {
            let n = word(&mut b)? as i16;
            tones.push(n);
            lut[i / 3][i % 3] = n as f32 * 0.0075;
        }
        let preserve = b.first() != Some(&0);
        parameters = [1., if preserve { 1. } else { 0. }, 0., 0.];
        (11, json!({"tones":tones,"preserve":preserve}))
    } else if let Some(bytes) = e.tags.get(b"blwh") {
        let mut tones = vec![];
        for (i, (k, anchor)) in [
            ("Rd  ", 49.84),
            ("Yllw", 96.76),
            ("Grn ", 86.25),
            ("Cyn ", 90.53),
            ("Bl  ", 29.79),
            ("Mgnt", 57.02),
        ]
        .iter()
        .enumerate()
        {
            let p = bytes
                .windows(8)
                .position(|w| &w[..4] == k.as_bytes() && &w[4..] == b"long")
                .ok_or_else(invalid)?;
            let n = i32::from_be_bytes(
                bytes
                    .get(p + 8..p + 12)
                    .ok_or_else(invalid)?
                    .try_into()
                    .map_err(|_| invalid())?,
            );
            tones.push(n);
            lut[i / 3][i % 3] = (n as f32 - anchor) * 0.01;
        }
        lut[2] = [0.; 4];
        parameters[0] = 1.;
        (12, json!({"tones":tones}))
    } else if let Some(bytes) = e.tags.get(b"curv") {
        let mut b = *bytes;
        take(&mut b, 5)?;
        let flags = word(&mut b)?;
        let mut curves = vec![vec![[0f32, 0.], [1., 1.]]; 4];
        for (c, pts) in curves.iter_mut().enumerate() {
            if flags & (1 << c) != 0 {
                let n = word(&mut b)?;
                if !(2..=256).contains(&n) {
                    return Err(invalid());
                }
                pts.clear();
                for _ in 0..n {
                    let y = word(&mut b)?;
                    let x = word(&mut b)?;
                    pts.push([x as f32 / 255., y as f32 / 255.]);
                }
            }
        }
        let sample = |c: usize, x: f32| {
            let p = &curves[c];
            let j = p.partition_point(|q| q[0] < x).clamp(1, p.len() - 1);
            let [x0, y0] = p[j - 1];
            let [x1, y1] = p[j];
            y0 + (y1 - y0) * ((x - x0) / (x1 - x0).max(1e-6)).clamp(0., 1.)
        };
        for a in &mut lut {
            for c in 0..3 {
                a[c] = sample(0, sample(c + 1, a[c]));
            }
        }
        (0, json!({"curves":curves,"modes":[[],[],[],[]]}))
    } else {
        match l.adjustment.as_ref() {
            Some(A::Levels {
                in_black,
                in_white,
                gamma,
                out_black,
                out_white,
            }) => {
                if in_white <= in_black || *gamma <= 0. {
                    return Err(invalid());
                }
                for a in &mut lut {
                    let x = ((a[0] as f64 * 255. - in_black) / (in_white - in_black))
                        .clamp(0., 1.)
                        .powf(1. / gamma);
                    a[..3].fill(((out_black + (out_white - out_black) * x) / 255.) as f32);
                }
                (
                    1,
                    json!({"levels":[in_black,in_white,gamma,out_black,out_white]}),
                )
            }
            Some(A::HueSaturation {
                hue,
                saturation,
                lightness,
                colorize,
            }) => {
                parameters = [
                    *hue as f32 / 360.,
                    *saturation as f32 / 100.,
                    *lightness as f32 / 100.,
                    if *colorize { 1. } else { 0. },
                ];
                (
                    2,
                    json!({"hue":hue,"saturation":saturation,"lightness":lightness,"colorize":colorize}),
                )
            }
            Some(A::Invert) => {
                for a in &mut lut {
                    let x = 1. - a[0];
                    a[..3].fill(x);
                }
                (
                    0,
                    json!({"curves":[[[0,1],[1,0]],[[0,0],[1,1]],[[0,0],[1,1]],[[0,0],[1,1]]]}),
                )
            }
            Some(_) => return Err(Error::Unsupported(format!("PSD adjustment {}", l.name))),
            None => return Ok(None),
        }
    };
    Ok(Some((
        Adjustment {
            kind,
            parameters,
            lut,
        },
        v.to_string(),
    )))
}
fn charge(total: &mut u64, w: u32, h: u32) -> Result<()> {
    dimensions(w, h)?;
    *total += u64::from(w) * u64::from(h);
    if *total > MAX_PIXELS {
        return Err(Error::Limit("PSD raster budget"));
    }
    Ok(())
}
pub(crate) fn encode(
    mut out: impl Write,
    s: &DocumentSnapshot,
    t: &CancellationToken,
) -> Result<()> {
    let mut doc = WDoc::new(s.width, s.height);
    let mut ranges = Vec::new();
    let mut parents = vec![];
    let mut total = 0;
    for l in s.layers().iter().rev().filter(|l| !l.is_mask()) {
        check(t)?;
        while parents.last().copied().unwrap_or(0) != l.parent_id() {
            parents.pop().ok_or_else(invalid)?;
            doc.layers.push(WLayer::group_end());
            ranges.push([0; 9]);
        }
        let a = l.appearance();
        let prop = l.properties();
        let key = *KEYS[a.blend as usize];
        let mut w = if l.is_group() {
            parents.push(l.id());
            WLayer::group(l.name(), true, key)
        } else if l.adjustment_filter().is_some() {
            WLayer::empty(l.name(), filters(l)?)
        } else {
            let (ww, wh) = l.white_extent();
            let mut bounds = if ww > 0 || l.is_image() {
                Some((
                    0,
                    0,
                    if l.is_image() {
                        s.width as i32
                    } else {
                        ww as i32
                    },
                    if l.is_image() {
                        s.height as i32
                    } else {
                        wh as i32
                    },
                ))
            } else {
                None
            };
            for (c, _) in l.tiles() {
                let x = c.signed_x() * 64;
                let y = c.signed_y() * 64;
                bounds = Some(bounds.map_or((x, y, x + 64, y + 64), |(u, v, r, b)| {
                    (u.min(x), v.min(y), r.max(x + 64), b.max(y + 64))
                }));
            }
            let (x, y, r, b) = bounds.unwrap_or((0, 0, 1, 1));
            let width = (r - x) as u32;
            let height = (b - y) as u32;
            charge(&mut total, width, height)?;
            use rayon::prelude::*;
            let mut pixels = vec![[0.0; 4]; width as usize * height as usize];
            let rows_per_job = (262144 / width as usize).max(8);
            pixels
                .par_chunks_mut(width as usize)
                .enumerate()
                .with_min_len(rows_per_job)
                .try_for_each(|(i, out)| -> Result<()> {
                    check(t)?;
                    let row = l.read_local_row(x.into(), i64::from(y) + i as i64, width)?;
                    for (dst, p) in out.iter_mut().zip(row) {
                        *dst = raster::straight8(p.components()).map(|v| v as f32 / 255.);
                    }
                    Ok(())
                })?;
            WLayer::pixels(
                l.name(),
                Rect::new(x + a.offset_x, y + a.offset_y, r - x, b - y),
                pixels,
            )
        };
        w.hidden = !prop.visible;
        w.opacity = (prop.opacity * 255.).round() as u8;
        w.clipping = l.is_clipped();
        w.blend = key;
        w.blocks
            .push((*b"iOpa", vec![(a.fill * 255.).round() as u8, 0, 0, 0]));
        w.blocks
            .push((*b"dvBF", vec![a.advanced[0] as u8, 0, 0, 0]));
        w.blocks
            .push((*b"clbl", vec![u8::from(a.advanced[0] & 32 == 0), 0, 0, 0]));
        w.blocks
            .push((*b"knko", vec![u8::from(a.advanced[0] & 24 != 0), 0, 0, 0]));
        if let Some(m) = s
            .layers()
            .iter()
            .find(|m| m.is_mask() && m.parent_id() == l.id())
        {
            let mut data = vec![];
            let (mw, mh) = if m.tile_count() == 0 {
                (1, 1)
            } else {
                (s.width, s.height)
            };
            charge(&mut total, mw, mh)?;
            for y in 0..mh {
                check(t)?;
                data.extend(
                    m.read_canvas_row(0, y, mw)?
                        .iter()
                        .map(|p| 1. - p.alpha() * m.properties().opacity),
                );
            }
            w.mask = Some(WMask {
                rect: Rect::new(0, 0, mw as i32, mh as i32),
                data,
                default_color: 255,
                disabled: !m.properties().visible,
            });
        }
        doc.layers.push(w);
        ranges.push(a.advanced);
    }
    for _ in parents {
        doc.layers.push(WLayer::group_end());
        ranges.push([0; 9]);
    }
    doc.layers.reverse();
    ranges.reverse();
    if doc.layers.len() > 4096 {
        return Err(Error::Limit("PSD layers"));
    }
    doc.composite = Some(
        raster::merged(s, t)?
            .chunks_exact(4)
            .map(|p| [p[0], p[1], p[2], p[3]].map(|v| v as f32 / 255.))
            .collect(),
    );
    check(t)?;
    let mut bytes = write::write(&doc);
    drop(doc);
    // Insert native Blend If ranges without moving the channel payload per layer.
    let changes: Vec<_> = records(&bytes)?
        .iter()
        .zip(ranges)
        .filter(|(_, v)| v[1..].iter().any(|x| *x != 0))
        .map(|(e, a)| (e.extra_at, e.ranges_at, a))
        .collect();
    let added = changes.len() * 32;
    if bytes.len() + added > crate::MAX_INPUT as usize {
        return Err(Error::Limit("PSD exceeds reopen budget"));
    }
    let bump = |b: &mut [u8], p: usize, n: usize| {
        let len = u32::from_be_bytes([b[p], b[p + 1], b[p + 2], b[p + 3]]);
        b[p..p + 4].copy_from_slice(&(len + n as u32).to_be_bytes());
    };
    if added > 0 {
        bump(&mut bytes, 34, added);
        bump(&mut bytes, 38, added);
    }
    let mut from = 0;
    for (extra, pos, a) in changes {
        bump(&mut bytes, extra, 32);
        out.write_all(&bytes[from..pos])?;
        out.write_all(&32u32.to_be_bytes())?;
        for r in &a[1..] {
            let [p, q, r, s] = r.to_le_bytes();
            out.write_all(&[p, q, 255 - r, 255 - s])?;
        }
        from = pos + 4;
    }
    out.write_all(&bytes[from..])?;
    Ok(())
}

fn flatten(tree: &[Node], parent: Option<usize>, out: &mut Vec<(usize, Option<usize>)>) {
    for n in tree.iter().rev() {
        match n {
            Node::Layer(i) => out.push((*i, parent)),
            Node::Group { layer, children } => {
                flatten(children, Some(*layer), out);
                out.push((*layer, parent));
            }
        }
    }
}
pub(crate) fn decode(
    bytes: Vec<u8>,
    t: &CancellationToken,
    options: paint_core::DocumentOptions,
    storage: Arc<paint_storage::ScratchSpace>,
) -> Result<Document> {
    let bytes: Arc<[u8]> = bytes.into();
    let mut psd = Psd::parse(bytes.clone()).map_err(codec)?;
    let (w, h) = (psd.width, psd.height);
    dimensions(w, h)?;
    if psd.psb || psd.depth != 8 || psd.mode != effectcraft_psd::ColorMode::Rgb {
        return Err(Error::Unsupported("PSD requires 8-bit RGB".into()));
    }
    let extra = records(&bytes)?;
    if extra.len() != psd.layers.len() {
        return Err(invalid());
    }
    let mut order = vec![];
    flatten(&psd.tree(), None, &mut order);
    let mut layers = vec![];
    let mut appearances = vec![];
    let mut hierarchy = vec![];
    let mut clips = vec![];
    let mut ids = vec![0; psd.layers.len()];
    let mut filters = vec![];
    let mut total = 0;
    let mut tiles = 0;
    let mut stage = |p: effectcraft_psd::Pixels,
                     name: String,
                     properties: LayerProperties,
                     x: i32,
                     y: i32|
     -> Result<ImportedLayer> {
        let bytes = p
            .data
            .into_iter()
            .flat_map(|v| v.map(|a| (a * 255.).round() as u8))
            .collect();
        let image = image::RgbaImage::from_raw(p.width, p.height, bytes).ok_or_else(invalid)?;
        raster::stage_local(
            &image.into(),
            raster::Placement {
                name,
                properties,
                x,
                y,
                width: w,
                height: h,
            },
            &mut tiles,
            t,
            Some((x, y)),
        )
    };
    if order.is_empty() {
        let p = psd.composite().map_err(codec)?;
        layers.push(stage(p, "Background".into(), Default::default(), 0, 0)?);
        return Ok(Document::from_import_with_storage(
            w, h, layers, 0, options, storage,
        )?);
    }
    for (i, parent) in order {
        check(t)?;
        let l = psd.layers[i].clone();
        let e = &extra[i];
        let f = adjustment(&l, e)?;
        let properties = LayerProperties {
            visible: !l.hidden,
            opacity: l.opacity as f32 / 255.,
        };
        let name = if l.name.is_empty() {
            format!("Layer {}", i + 1)
        } else {
            l.name.clone()
        };
        psd.layers[i].mask = None;
        let mut layer = ImportedLayer {
            name: name.clone(),
            properties,
            tiles: BTreeMap::new(),
        };
        if !l.is_group() && f.is_none() && (l.has_pixels() || l.fill.is_some()) {
            let r = l.rect;
            charge(&mut total, r.width().max(1), r.height().max(1))?;
            let p = psd.layer_pixels(i, false).map_err(codec)?;
            layer = stage(p, name, properties, r.left, r.top)?;
        }
        if l.mask.is_some() || f.is_some() {
            let mut mask = ImportedLayer {
                name: "蒙版".into(),
                properties: Default::default(),
                tiles: BTreeMap::new(),
            };
            if let Some(mut m) = l.mask {
                // A white default leaves pixels outside the mask rectangle untouched.
                // Avoid allocating a canvas-sized float buffer for every empty adjustment mask.
                let rect = if m.default_color == 255 && m.rect.width() > 0 && m.rect.height() > 0 {
                    m.rect
                } else {
                    Rect::new(0, 0, w as i32, h as i32)
                };
                charge(&mut total, rect.width(), rect.height())?;
                mask.properties.visible = !m.disabled;
                m.disabled = false;
                let target = &mut psd.layers[i];
                target.mask = Some(m);
                target.channels.retain(|c| c.id == -2);
                target.fill = Some([1.; 3]);
                target.rect = rect;
                let mut p = psd.layer_pixels(i, true).map_err(codec)?;
                for v in &mut p.data {
                    *v = [0., 0., 0., 1. - v[3]];
                }
                mask = stage(p, mask.name, mask.properties, rect.left, rect.top)?;
            }
            layers.push(mask);
            appearances.push(LayerAppearance::default());
            hierarchy.push((Some(i), false, true, (0, 0)));
            clips.push(false);
        }
        ids[i] = layers.len() as u64 + 1;
        if let Some((f, c)) = f {
            filters.push((ids[i], f, c));
        }
        let mode = KEYS
            .iter()
            .position(|k| **k == l.blend)
            .ok_or_else(|| Error::Unsupported(format!("PSD blend {}", l.blend_key())))?;
        appearances.push(LayerAppearance {
            blend: BlendMode::from_id(mode as u32)?,
            fill: l.fill_opacity as f32 / 255.,
            advanced: e.advanced,
            locks: u32::from(l.protect_transparency && !l.is_group()),
            ..Default::default()
        });
        hierarchy.push((parent, l.is_group(), false, (0, 0)));
        clips.push(l.clipping);
        layers.push(layer);
    }
    let hierarchy: Vec<_> = hierarchy
        .into_iter()
        .map(|(p, g, m, w)| (p.map_or(0, |i| ids[i]), g, m, w))
        .collect();
    let mut doc = Document::from_import_with_appearance(
        w,
        h,
        layers,
        hierarchy.len() - 1,
        options,
        storage,
        Some(appearances),
    )?;
    doc.set_import_nodes(&hierarchy)?;
    doc.set_import_clipping(&clips)?;
    for (id, f, c) in filters {
        doc.set_import_filter(id, f, c)?;
    }
    Ok(doc)
}
