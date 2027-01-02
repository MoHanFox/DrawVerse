use crate::{
    check, dimensions,
    raster::{self, Placement},
    Error, Result, MAX_PIXELS,
};
use paint_core::{Document, DocumentOptions, DocumentSnapshot, LayerProperties};
use paint_render::{CpuRenderer, FramePixels, PixelFormat, Region, RenderRequest, Renderer};
use paint_task::CancellationToken;
use quick_xml::{events::Event, Reader};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Cursor, Read, Seek, Write},
};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

fn safe_path(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 1024
        && !name.contains(['\\', ':', '\0'])
        && name
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}
fn entry(archive: &mut ZipArchive<Cursor<&[u8]>>, name: &str, max: u64) -> Result<Vec<u8>> {
    if !safe_path(name) {
        return Err(Error::Invalid("unsafe archive path"));
    }
    let mut file = archive.by_name(name)?;
    if file.size() > max {
        return Err(Error::Limit("archive entry bytes"));
    }
    let expected = file.size();
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(expected as usize).map_err(|_|Error::Limit("archive allocation"))?;
    Read::by_ref(&mut file)
        .take(expected + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 != expected {
        return Err(Error::Limit("archive entry bytes"));
    }
    Ok(bytes)
}
fn attributes(event: &quick_xml::events::BytesStart<'_>) -> Result<BTreeMap<String, String>> {
    let mut result = BTreeMap::new();
    for a in event.attributes() {
        let a = a.map_err(|e| Error::Codec(e.to_string()))?;
        let name = std::str::from_utf8(a.key.as_ref())
            .map_err(|_| Error::Invalid("XML attribute UTF-8"))?
            .to_owned();
        let value = a
            .unescape_value()
            .map_err(|e| Error::Codec(e.to_string()))?
            .into_owned();
        if result.insert(name, value).is_some() {
            return Err(Error::Invalid("duplicate XML attribute"));
        }
    }
    Ok(result)
}
fn append_ranges(xml:&mut String, ranges:[u32;9]) {
    for (i,value) in ranges.iter().enumerate() {
        if *value!=0 {xml.push_str(&format!(" dv:range{i}=\"{value}\""));}
    }
}
fn number<T: std::str::FromStr>(
    attrs: &mut BTreeMap<String, String>,
    name: &str,
    default: Option<T>,
) -> Result<T> {
    match attrs.remove(name) {
        Some(v) => v
            .parse()
            .map_err(|_| Error::Invalid("invalid XML numeric attribute")),
        None => default.ok_or(Error::Invalid("missing XML numeric attribute")),
    }
}
struct LayerSpec {
    parent: Option<usize>,
    group: bool,
    mask: bool,
    mask_linked: bool,
    clipped: bool,
    white: (u32, u32),
    explicit_id: u64,
    explicit_parent: u64,
    placement: Placement,
    src: String,
    selected: bool,
    appearance: Option<paint_core::LayerAppearance>,
    local: Option<(i32, i32)>,
}
fn parse_node(
    e: &quick_xml::events::BytesStart<'_>,
    width: u32,
    height: u32,
    owned: bool,
    group: bool,
    index: usize,
    parent: Option<usize>,
) -> Result<LayerSpec> {
    let mut a = attributes(e)?;
    let isolation = a.remove("isolation").unwrap_or_else(|| "isolate".into());
    if group && isolation != "auto" && isolation != "isolate" {
        return Err(Error::Unsupported(
            "unknown OpenRaster group isolation".into(),
        ));
    }
    let src = if group {
        String::new()
    } else {
        a.remove("src")
            .ok_or(Error::Invalid("missing layer source"))?
    };
    if !group && !safe_path(&src) {
        return Err(Error::Invalid("unsafe layer path"));
    }
    let name = a
        .remove("name")
        .unwrap_or_else(|| format!("Layer {}", index + 1));
    let x = number(&mut a, "x", Some(0i32))?;
    let y = number(&mut a, "y", Some(0i32))?;
    if group && (x != 0 || y != 0) {
        return Err(Error::Unsupported("nonzero group position".into()));
    }
    let mut opacity = number(&mut a, "opacity", Some(1f32))?;
    if !opacity.is_finite() || !(0.0..=1.0).contains(&opacity) {
        return Err(Error::Invalid("layer opacity"));
    }
    let visible = match a.remove("visibility").as_deref().unwrap_or("visible") {
        "visible" => true,
        "hidden" => false,
        _ => return Err(Error::Invalid("layer visibility")),
    };
    let standard = parse_blend(
        a.remove("composite-op")
            .as_deref()
            .unwrap_or("svg:src-over"),
    )?;
    let default_blend = if group
        && isolation == "auto"
        && standard == paint_core::BlendMode::Normal
        && opacity == 1.
    {
        paint_core::BlendMode::PassThrough
    } else {
        standard
    };
    let (appearance, local) = if owned {
        let fill = number(&mut a, "dv:fill", Some(1f32))?;
        let blend = paint_core::BlendMode::from_id(number(
            &mut a,
            "dv:blend",
            Some(default_blend as u32),
        )?)?;
        let locks = number(&mut a, "dv:locks", Some(0u32))?;
        let offset_x = number(&mut a, "dv:offset-x", Some(0i32))?;
        let offset_y = number(&mut a, "dv:offset-y", Some(0i32))?;
        let lx = number(&mut a, "dv:local-x", Some(x))?;
        let ly = number(&mut a, "dv:local-y", Some(y))?;
        let dissolve_seed = number(&mut a, "dv:seed", Some(0u32))?;
        opacity = number(&mut a, "dv:opacity", Some(opacity))?;
        let mut advanced=[0;9];
        for (i,v) in advanced.iter_mut().enumerate() {
            *v=number(&mut a,&format!("dv:range{i}"),Some(0u32))?;
        }
        let options = paint_core::LayerAppearance {
            advanced,
            fill,
            blend,
            locks,
            offset_x,
            offset_y,
            dissolve_seed,
        };
        if standard != parse_blend(standard_blend(blend))? {
            return Err(Error::Invalid("conflicting blend extension"));
        }
        if blend == paint_core::BlendMode::PassThrough && (!group || isolation != "auto") {
            return Err(Error::Invalid("pass through requires auto-isolated group"));
        }
        options.validate()?;
        if lx.checked_add(offset_x) != Some(x)
            || ly.checked_add(offset_y) != Some(y)
            || !opacity.is_finite()
            || !(0. ..=1.).contains(&opacity)
        {
            return Err(Error::Invalid("layer extension position/opacity"));
        }
        (Some(options), Some((lx, ly)))
    } else {
        (
            if default_blend == paint_core::BlendMode::Normal {
                None
            } else {
                Some(paint_core::LayerAppearance {
                    blend: default_blend,
                    ..Default::default()
                })
            },
            None,
        )
    };
    let clipped = if owned {
        number::<u32>(&mut a, "dv:clipped", Some(0))?
    } else {
        0
    };
    if clipped > 1 {
        return Err(Error::Invalid("invalid clipping flag"));
    }
    let (mask, white, explicit_id, explicit_parent) = if owned {
        let mask = number::<u32>(&mut a, "dv:mask", Some(0))?;
        let white = (
            number(&mut a, "dv:white-width", Some(0u32))?,
            number(&mut a, "dv:white-height", Some(0u32))?,
        );
        if mask > 1 || (group && mask != 0) {
            return Err(Error::Invalid("invalid mask kind"));
        }
        (
            mask == 1,
            white,
            number(&mut a, "dv:id", Some(0u64))?,
            number(&mut a, "dv:parent", Some(0u64))?,
        )
    } else {
        (false, (0, 0), 0, 0)
    };
    let mask_linked = if owned {
        number::<u32>(&mut a, "dv:mask-linked", Some(1))?
    } else {
        1
    };
    if mask_linked > 1 || (!mask && mask_linked == 0) {
        return Err(Error::Invalid("invalid mask link flag"));
    }
    let selected = match a.remove("selected").as_deref().unwrap_or("false") {
        "true" => true,
        "false" => false,
        _ => return Err(Error::Invalid("layer selected flag")),
    };
    if !a.is_empty() {
        return Err(Error::Unsupported("layer metadata".into()));
    }
    Ok(LayerSpec {
        parent,
        group,
        mask,
        mask_linked: mask_linked == 1,
        clipped: clipped == 1,
        white,
        explicit_id,
        explicit_parent,
        placement: Placement {
            name,
            properties: LayerProperties { visible, opacity },
            x,
            y,
            width,
            height,
        },
        src,
        selected,
        appearance,
        local,
    })
}
type ParsedStack = (u32, u32, Vec<LayerSpec>, bool, paint_core::Selection, u32);
fn parse_stack(xml: &[u8]) -> Result<ParsedStack> {
    let mut reader = Reader::from_reader(xml);
    reader.config_mut().trim_text(true);
    let mut width = 0;
    let mut height = 0;
    let mut owned = false;
    let mut extension_version = 0;
    let mut selection = paint_core::Selection::default();
    let mut editable = false;
    let mut image_seen = false;
    let mut image_open = false;
    let mut stack_seen = false;
    let mut stacks = Vec::<Option<usize>>::new();
    let mut paired_layer = false;
    let mut layers = Vec::new();
    loop {
        let event = reader
            .read_event()
            .map_err(|e| Error::Codec(e.to_string()))?;
        match event {
            Event::Start(ref e) if e.name().as_ref() == b"image" && !image_seen => {
                image_seen = true;
                image_open = true;
                let mut a = attributes(e)?;
                width = number(&mut a, "w", None)?;
                height = number(&mut a, "h", None)?;
                dimensions(width, height)?;
                let marker = number::<u32>(&mut a, "dv:editable", Some(0))?;
                if marker != 0 && marker != 2 {
                    return Err(Error::Unsupported("editable extension version".into()));
                }
                editable = marker == 2;
                if let Some(ns) = a.remove("xmlns:dv") {
                    extension_version = number::<u32>(&mut a, "dv:version", Some(1))?;
                    if ns != "urn:drawverse:layers:1" || !matches!(extension_version, 1..=7) {
                        return Err(Error::Unsupported(
                            "DrawVerse layer extension version".into(),
                        ));
                    }
                    owned = true;
                }
                if owned && extension_version >= 4 {
                    if let Some(text) = a.remove("dv:selection") {
                        selection = paint_core::Selection::from_text(&text)?;
                    }
                }
                a.remove("version");
                a.remove("name");
                let xr: u32 = number(&mut a, "xres", Some(72))?;
                let yr: u32 = number(&mut a, "yres", Some(72))?;
                if xr != 72 || yr != 72 {
                    return Err(Error::Unsupported("document DPI metadata".into()));
                }
                if !a.is_empty() {
                    return Err(Error::Unsupported("image metadata".into()));
                }
            }
            Event::Start(ref e)
                if e.name().as_ref() == b"stack"
                    && image_open
                    && !paired_layer
                    && stacks.is_empty()
                    && !stack_seen =>
            {
                if !attributes(e)?.is_empty() {
                    return Err(Error::Unsupported("root stack properties".into()));
                }
                stack_seen = true;
                stacks.push(None);
            }
            Event::Start(ref e) | Event::Empty(ref e)
                if image_open
                    && !paired_layer
                    && !stacks.is_empty()
                    && matches!(e.name().as_ref(), b"stack" | b"layer") =>
            {
                if layers.len() >= 256 {
                    return Err(Error::Limit("more than 256 OpenRaster nodes"));
                }
                let group = e.name().as_ref() == b"stack";
                let paired = matches!(event, Event::Start(_));
                if group && stacks.len() > 16 {
                    return Err(Error::Limit("group nesting exceeds 16"));
                }
                let index = layers.len();
                let parent = *stacks.last().expect("open root stack");
                layers.push(parse_node(e, width, height, owned, group, index, parent)?);
                if paired {
                    if group {
                        stacks.push(Some(index));
                    } else {
                        paired_layer = true;
                    }
                }
            }
            Event::End(ref e) if e.name().as_ref() == b"layer" && paired_layer => {
                paired_layer = false;
            }
            Event::End(ref e)
                if e.name().as_ref() == b"stack" && !paired_layer && !stacks.is_empty() =>
            {
                stacks.pop();
            }
            Event::End(ref e)
                if e.name().as_ref() == b"image"
                    && image_open
                    && !paired_layer
                    && stacks.is_empty()
                    && stack_seen =>
            {
                image_open = false;
            }
            Event::Decl(_) | Event::Comment(_) => {}
            Event::Text(ref e) if e.iter().all(u8::is_ascii_whitespace) => {}
            Event::Eof => break,
            _ => {
                return Err(Error::Unsupported(
                    "OpenRaster XML entities or unsupported content".into(),
                ))
            }
        }
    }
    if image_open || !image_seen || !stack_seen || !stacks.is_empty() || paired_layer {
        return Err(Error::Invalid("incomplete layer stack"));
    }
    if layers.iter().filter(|l| l.selected).count() > 1 {
        return Err(Error::Invalid("multiple selected layers"));
    }
    if editable && !owned {
        return Err(Error::Invalid("editable marker namespace"));
    }
    if extension_version >= 2 && layers.iter().any(|l| l.explicit_id == 0) {
        return Err(Error::Invalid("version 2 requires explicit IDs"));
    }
    if extension_version < 6 && layers.iter().any(|l| !l.mask_linked) {
        return Err(Error::Invalid("mask link requires extension version 6"));
    }
    if extension_version < 3 && layers.iter().any(|l| l.clipped) {
        return Err(Error::Invalid("clipping requires extension version 3"));
    }
    if extension_version < 2
        && layers
            .iter()
            .any(|l| l.mask || l.white != (0, 0) || l.explicit_id != 0 || l.explicit_parent != 0)
    {
        return Err(Error::Invalid("new metadata requires extension version 2"));
    }
    if layers.iter().any(|l| l.explicit_id != 0) {
        let ids: BTreeMap<_, _> = layers
            .iter()
            .enumerate()
            .map(|(i, l)| (l.explicit_id, i))
            .collect();
        if ids.len() != layers.len() || ids.contains_key(&0) {
            return Err(Error::Invalid("duplicate/missing extension IDs"));
        }
        for layer in &mut layers {
            layer.parent = if layer.explicit_parent == 0 {
                None
            } else {
                Some(
                    *ids.get(&layer.explicit_parent)
                        .ok_or(Error::Invalid("missing extension parent"))?,
                )
            };
        }
    } else if layers
        .iter()
        .any(|l| l.mask || l.white != (0, 0) || l.explicit_parent != 0)
    {
        return Err(Error::Invalid("mask extension requires explicit IDs"));
    }
    Ok((
        width,
        height,
        layers,
        editable,
        selection,
        extension_version,
    ))
}
pub(crate) fn decode(
    bytes: &[u8],
    token: &CancellationToken,
    options: DocumentOptions,
    storage: std::sync::Arc<paint_storage::ScratchSpace>,
) -> Result<Document> {
    // zip's filename index collapses duplicate entries. Inspect the original
    // single-disk entry count. Large offsets may still use ZIP64.
    let footer = bytes
        .windows(4)
        .enumerate()
        .rev()
        .find_map(|(i, p)| {
            if p == b"PK\x05\x06" && i + 22 <= bytes.len() {
                let comment = u16::from_le_bytes([bytes[i + 20], bytes[i + 21]]) as usize;
                (i + 22 + comment == bytes.len()).then_some(i)
            } else {
                None
            }
        })
        .ok_or(Error::Invalid("missing ZIP footer"))?;
    let count = u16::from_le_bytes([bytes[footer + 10], bytes[footer + 11]]) as usize;
    if bytes[footer + 4..footer + 8] != [0; 4]
        || bytes[footer + 8..footer + 10] != bytes[footer + 10..footer + 12]
        || count == 65535
    {
        return Err(Error::Unsupported("multi-disk or ZIP64 archive".into()));
    }
    if count > 1024 {
        return Err(Error::Limit("archive entry count"));
    }
    if bytes.len() < 38
        || &bytes[30..38] != b"mimetype"
        || bytes[8..10] != [0; 2]
        || bytes[26..28] != [8, 0]
    {
        return Err(Error::Invalid("first ZIP entry must be stored mimetype"));
    }
    let mut zip = ZipArchive::new(Cursor::new(bytes))?;
    if zip.len() != count {
        return Err(Error::Invalid("duplicate archive entry"));
    }
    if zip.len() > 1024 {
        return Err(Error::Limit("archive entry count"));
    }
    let mut names = BTreeSet::new();
    let mut total = 0u64;
    for i in 0..zip.len() {
        check(token)?;
        let f = zip.by_index(i)?;
        let name = f.name()?;
        if !safe_path(name.trim_end_matches('/')) || !names.insert(name.into_owned()) {
            return Err(Error::Invalid("unsafe/duplicate archive entry"));
        }
        if !matches!(
            f.compression(),
            CompressionMethod::Stored | CompressionMethod::Deflated
        ) {
            return Err(Error::Unsupported("ZIP compression".into()));
        }
        // Deflate cannot encode more than 258 bytes per pair of one-bit symbols.
        if f.size() > f.compressed_size().saturating_mul(1032) {
            return Err(Error::Limit("impossible ZIP expansion"));
        }
        total = total
            .checked_add(f.size())
            .ok_or(Error::Limit("archive size overflow"))?;
    }
    {
        let first = zip.by_index(0)?;
        if first.name()? != "mimetype" || first.compression() != CompressionMethod::Stored {
            return Err(Error::Invalid(
                "OpenRaster mimetype must be first and stored",
            ));
        }
    }
    if entry(&mut zip, "mimetype", 64)? != b"image/openraster" {
        return Err(Error::Invalid("OpenRaster mimetype"));
    }
    if !names.contains("mergedimage.png") || !names.contains("Thumbnails/thumbnail.png") {
        return Err(Error::Invalid("missing merged image/thumbnail"));
    }
    let standard = entry(&mut zip, "stack.xml", 1024 * 1024)?;
    let (sw, sh, standard_specs, use_manifest, standard_selection, standard_version) =
        parse_stack(&standard)?;
    let (w, h, specs, selection, model_version) = if use_manifest {
        let (w, h, specs, nested, selection, version) =
            parse_stack(&entry(&mut zip, "drawverse/stack.xml", 1024 * 1024)?)?;
        if nested || (sw, sh) != (w, h) {
            return Err(Error::Invalid("manifest/fallback conflict"));
        }
        (w, h, specs, selection, version)
    } else {
        (sw, sh, standard_specs, standard_selection, standard_version)
    };
    let selection=if names.contains("drawverse/selection.txt") && !selection.enabled() {
        let encoded=entry(&mut zip,"drawverse/selection.txt",128*1024*1024)?;
        paint_core::Selection::from_text(std::str::from_utf8(&encoded).map_err(|_|Error::Invalid("selection encoding"))?)?
    } else {selection};
    let active = specs.iter().position(|l| l.selected).unwrap_or(0);
    let embedded_active = specs.get(active).map_or(0, |l|l.explicit_id);
    let mut layers = Vec::new();
    let mut appearances = Vec::new();
    let mut has_extension = false;
    let mut pixels = 0u64;
    let mut tiles = 0;
    let node_count = specs.len();
    let mut mask_links: Vec<_> = specs.iter().map(|s| s.mask_linked).collect();
    mask_links.reverse();
    let mut clipping: Vec<_> = specs.iter().map(|s| s.clipped).collect();
    clipping.reverse();
    let mut hierarchy: Vec<_> = specs
        .iter()
        .map(|s| {
            (
                s.parent.map_or(0, |i| (node_count - i) as u64),
                s.group,
                s.mask,
                s.white,
            )
        })
        .collect();
    hierarchy.reverse();
    use rayon::prelude::*;
    // Clone the archive index and give each decoder an independent cursor.
    // Admit only a bounded batch, charging dimensions before decoding.
    let mut specs = specs.into_iter().peekable();
    while specs.peek().is_some() {
        let mut batch = Vec::new();
        let mut area = 0u64;
        while batch.len() < 6 {
            let Some(spec) = specs.peek() else { break };
            check(token)?;
            if !spec.group {
                let mut header = [0u8; 24];
                zip.by_name(&spec.src)?.read_exact(&mut header)?;
                if !header.starts_with(b"\x89PNG\r\n\x1a\n") {
                    return Err(Error::Invalid("OpenRaster layer must be PNG"));
                }
                let w = u32::from_be_bytes(header[16..20].try_into().unwrap());
                let h = u32::from_be_bytes(header[20..24].try_into().unwrap());
                let count = u64::from(w) * u64::from(h);
                if !batch.is_empty() && area.saturating_add(count) > 192 * 1024 * 1024 {
                    break;
                }
                pixels = pixels.saturating_add(count);
                if pixels > MAX_PIXELS {
                    return Err(Error::Limit("total layer raster pixels"));
                }
                area += count;
            }
            batch.push(specs.next().unwrap());
        }
        let decoded = batch
            .into_par_iter()
            .map(|spec| -> Result<_> {
                check(token)?;
                let layer = if spec.group {
                    paint_core::ImportedLayer {
                        name: spec.placement.name,
                        properties: spec.placement.properties,
                        tiles: BTreeMap::new(),
                    }
                } else {
                    let bytes = entry(&mut zip.clone(), &spec.src, crate::MAX_INPUT)?;
                    let image = raster::decode_image(&bytes, token)?;
                    raster::stage_local_with_white(
                        &image,
                        spec.placement,
                        &mut 0,
                        token,
                        spec.local,
                        spec.white,
                    )?
                };
                Ok((layer, spec.appearance))
            })
            .collect::<Result<Vec<_>>>()?;
        for (layer, appearance) in decoded {
            tiles += layer.tiles.len();
            if tiles > 1_000_000 {
                return Err(Error::Limit("logical document tile limit"));
            }
            has_extension |= appearance.is_some();
            appearances.push(appearance.unwrap_or_default());
            layers.push(layer);
        }
    }
    let active = layers.len().saturating_sub(1 + active);
    layers.reverse();
    appearances.reverse();
    if (matches!(model_version, 5 | 7)) != names.contains("drawverse/layers.bin") {
        return Err(Error::Invalid("image model/version mismatch"));
    }
    let model = if matches!(model_version, 5 | 7) {
        Some(entry(&mut zip, "drawverse/layers.bin", crate::MAX_INPUT)?)
    } else {
        None
    };
    let mut document = Document::from_import_with_appearance(
        w,
        h,
        layers,
        active,
        options,
        storage.clone(),
        if has_extension {
            Some(appearances)
        } else {
            None
        },
    )?;
    document.set_import_nodes(&hierarchy)?;
    document.set_import_clipping(&clipping)?;
    document.set_import_mask_links(&mask_links)?;
    if let Some(model) = model {
        document = Document::from_embedded_layers(
            w,
            h,
            &model,
            if embedded_active==0 {document.active_layer()}else{embedded_active},
            options,
            storage,
        )?;
    }
    if names.contains("drawverse/depth.txt") {
        let value = entry(&mut zip, "drawverse/depth.txt", 8)?;
        let depth = std::str::from_utf8(&value).ok().and_then(|s| s.parse().ok())
            .ok_or(Error::Invalid("RGB bit depth"))?;
        document.initialize_bit_depth(depth)?;
    }
    if names.contains("drawverse/dpi.txt") {
        let bytes = entry(&mut zip, "drawverse/dpi.txt", 16)?;
        let dpi = std::str::from_utf8(&bytes)
            .map_err(|_| Error::Invalid("dpi encoding"))?
            .parse::<u32>()
            .map_err(|_| Error::Invalid("dpi value"))?;
        document.initialize_dpi(dpi)?;
    }
    document.initialize_selection(selection)?;
    Ok(document)
}
fn escaped(s: &str) -> Result<String> {
    if s.chars()
        .any(|c| c < ' ' && !matches!(c, '\t' | '\n' | '\r'))
    {
        return Err(Error::Unsupported(
            "XML control character in layer name".into(),
        ));
    }
    Ok(s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
        .replace('\n', "&#10;")
        .replace('\r', "&#13;")
        .replace('\t', "&#9;"))
}
pub(crate) fn encode(
    writer: impl Write + Seek + Send,
    snapshot: &DocumentSnapshot,
    active: u64,
    token: &CancellationToken,
    replay: Option<&std::path::Path>,
) -> Result<()> {
    if snapshot.layers().len() > 256 {
        return Err(Error::Limit("more than 256 OpenRaster layers"));
    }
    let mut zip = ZipWriter::new(writer);
    zip.start_file(
        "mimetype",
        SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
    )?;
    zip.write_all(b"image/openraster")?;
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    if snapshot.layers().iter().any(|l| l.is_image() || l.adjustment_filter().is_some()) {
        zip.start_file("drawverse/layers.bin", options.compression_level(Some(1)).large_file(true))?;
        zip.write_all(&snapshot.embedded_layers()?)?;
    }
    let unlinked = snapshot
        .layers()
        .iter()
        .any(|l| l.is_mask() && !l.mask_linked());
    let model_version = match (snapshot.layers().iter().any(|l| l.is_image() || l.adjustment_filter().is_some()), unlinked) {
        (false, false) => 4,
        (true, false) => 5,
        (false, true) => 6,
        (true, true) => 7,
    };
    let selection_text=snapshot.selection().to_text();
    let inline_selection=if selection_text.len()>512*1024 {
        zip.start_file("drawverse/selection.txt",options)?;
        zip.write_all(selection_text.as_bytes())?;
        "3|0"
    } else {selection_text.as_str()};
    let mut xml=format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><image w=\"{}\" h=\"{}\" version=\"0.0.6\" xmlns:dv=\"urn:drawverse:layers:1\" dv:version=\"{}\" dv:selection=\"{}\"><stack>",snapshot.width,snapshot.height,model_version,inline_selection);
    let mut pixels = 0u64;
    let mut rasters = Vec::new();
    let mut open_groups = Vec::new();
    for (index, layer) in snapshot.layers().iter().rev().enumerate() {
        check(token)?;
        let xml_parent = if layer.is_mask() {
            let owner = snapshot
                .layers()
                .iter()
                .find(|l| l.id() == layer.parent_id())
                .ok_or(Error::Invalid("mask owner"))?;
            if owner.is_group() {
                owner.id()
            } else {
                owner.parent_id()
            }
        } else {
            layer.parent_id()
        };
        while open_groups.last().copied().unwrap_or(0) != xml_parent {
            if open_groups.pop().is_none() {
                return Err(Error::Invalid("invalid group order"));
            }
            xml.push_str("</stack>");
        }
        if layer.is_group() {
            let p = layer.properties();
            let a = layer.appearance();
            let mut extension = format!(
                " dv:id=\"{}\" dv:parent=\"{}\" dv:clipped=\"{}\"",
                layer.id(),
                layer.parent_id(),
                u32::from(layer.is_clipped())
            );
            append_ranges(&mut extension,a.advanced);
            xml.push_str(&format!("<stack{extension} name=\"{}\" opacity=\"{}\" visibility=\"{}\" composite-op=\"{}\" isolation=\"{}\" selected=\"{}\" dv:fill=\"{}\" dv:blend=\"{}\" dv:locks=\"{}\" dv:opacity=\"{}\" dv:seed=\"{}\">",escaped(layer.name())?,p.opacity*a.fill,if p.visible {"visible"} else {"hidden"},standard_blend(a.blend),if a.blend==paint_core::BlendMode::PassThrough {"auto"} else {"isolate"},layer.id()==active,a.fill,a.blend as u32,a.locks,p.opacity,a.dissolve_seed));
            open_groups.push(layer.id());
            continue;
        }
        let mut bounds: Option<(i64, i64, i64, i64)> = None;
        for (coord, tile) in layer.tiles() {
            check(token)?;
            if layer.white_extent() != (0, 0) {
                let x = i64::from(coord.signed_x()) * 64;
                let y = i64::from(coord.signed_y()) * 64;
                bounds = Some(bounds.map_or((x, y, x + 63, y + 63), |(a, b, c, d)| {
                    (a.min(x), b.min(y), c.max(x + 63), d.max(y + 63))
                }));
                continue;
            }
            let x = i64::from(coord.signed_x()) * 64;
            let y = i64::from(coord.signed_y()) * 64;
            if bounds.is_some_and(|(l, t, r, b)| x >= l && y >= t && x + 63 <= r && y + 63 <= b) {
                continue;
            }
            let tile_pixels = tile.try_pixels()?;
            for (dy, row) in tile_pixels.chunks_exact(64).enumerate() {
                if let Some(left) = row.iter().position(|p| p.alpha() > 0.) {
                    let right = row.iter().rposition(|p| p.alpha() > 0.).unwrap_or(left);
                    let (l, r, v) = (x + left as i64, x + right as i64, y + dy as i64);
                    bounds = Some(bounds.map_or((l, v, r, v), |(a, b, c, d)| {
                        (a.min(l), b.min(v), c.max(r), d.max(v))
                    }));
                }
            }
        }
        let (x, y, max_x, max_y) = bounds.unwrap_or((0, 0, 0, 0));
        let w = (max_x - x + 1) as u32;
        let h = (max_y - y + 1) as u32;
        dimensions(w, h)?;
        pixels += u64::from(w) * u64::from(h);
        if pixels > MAX_PIXELS {
            return Err(Error::Limit("total layer raster pixels"));
        }
        let path = format!("data/layer{index}.png");
        rasters.push((path.clone(), layer, x, y, w, h));
        let props = layer.properties();
        let a = layer.appearance();
        let mut extension=format!(" dv:id=\"{}\" dv:parent=\"{}\" dv:mask=\"{}\" dv:white-width=\"{}\" dv:white-height=\"{}\" dv:clipped=\"{}\"",layer.id(),layer.parent_id(),u32::from(layer.is_mask()),layer.white_extent().0,layer.white_extent().1,u32::from(layer.is_clipped()));
        if layer.is_mask() && !layer.mask_linked() {
            extension.push_str(" dv:mask-linked=\"0\"");
        }
        append_ranges(&mut extension,a.advanced);
        xml.push_str(&format!("<layer{extension} name=\"{}\" src=\"{path}\" x=\"{}\" y=\"{}\" opacity=\"{}\" visibility=\"{}\" composite-op=\"{}\" selected=\"{}\" dv:fill=\"{}\" dv:blend=\"{}\" dv:locks=\"{}\" dv:offset-x=\"{}\" dv:offset-y=\"{}\" dv:local-x=\"{x}\" dv:local-y=\"{y}\" dv:opacity=\"{}\" dv:seed=\"{}\"/>",escaped(layer.name())?,x+i64::from(a.offset_x),y+i64::from(a.offset_y),props.opacity*a.fill,if props.visible {"visible"}else{"hidden"},standard_blend(a.blend),layer.id()==active,a.fill,a.blend as u32,a.locks,a.offset_x,a.offset_y,props.opacity,a.dissolve_seed));
    }
    // Bound concurrent source buffers, and serialize only the ZIP writes.
    use rayon::prelude::*;
    // The stack references PNGs by path. Group similar sizes so one large
    // PNG does not leave the remaining workers idle at each batch barrier.
    rasters.sort_by_key(|(_, _, _, _, w, h)| std::cmp::Reverse(u64::from(*w) * u64::from(*h)));
    let merged = || -> Result<Vec<u8>> {
        let mut data = Vec::new();
        raster::png(
            &mut data,
            &raster::merged(snapshot, token)?,
            snapshot.width,
            snapshot.height,
        )?;
        Ok(data)
    };
    let mut write_layers = || -> Result<()> {
        let mut pending = rasters.as_slice();
        while !pending.is_empty() {
            let mut count = 0;
            let mut area = 0u64;
            for &(_, _, _, _, w, h) in pending.iter().take(16) {
                area += u64::from(w) * u64::from(h);
                if count > 0 && area > 256 * 1024 * 1024 {
                    break;
                }
                count += 1;
            }
            let (batch, rest) = pending.split_at(count);
            pending = rest;
            let encoded = batch
                .par_iter()
                .map(|&(_, layer, x, y, w, h)| -> Result<_> {
                    check(token)?;
                    let mut rgba = vec![0u8; w as usize * h as usize * 4];
                    if layer.white_extent() == (0, 0) && !layer.is_image() {
                        let stride = w as usize * 4;
                        let first = y.div_euclid(64);
                        let mut bands = vec![
                            Vec::new();
                            ((y + i64::from(h) - 1).div_euclid(64) - first + 1)
                                as usize
                        ];
                        for (coord, tile) in layer.tiles() {
                            let band = i64::from(coord.signed_y()) - first;
                            if let Some(list) = bands.get_mut(band as usize) {
                                list.push((coord, tile));
                            }
                        }
                        let mut rest = rgba.as_mut_slice();
                        let mut jobs = Vec::new();
                        for (i, tiles) in bands.into_iter().enumerate() {
                            let top = (first + i as i64) * 64;
                            let skip = (y - top).max(0) as usize;
                            let size = rest.len().min((64 - skip) * stride);
                            let (rows, tail) = rest.split_at_mut(size);
                            rest = tail;
                            jobs.push((rows, skip, tiles));
                        }
                        jobs.into_par_iter()
                            .try_for_each(|(rows, skip, tiles)| -> Result<()> {
                                check(token)?;
                                for (coord, tile) in tiles {
                                    let dx = i64::from(coord.signed_x()) * 64 - x;
                                    let left = dx.max(0) as usize;
                                    let right = (dx + 64).min(i64::from(w)).max(0) as usize;
                                    if left >= right {
                                        continue;
                                    }
                                    let pixels = tile.try_pixels()?;
                                    let offset = (left as i64 - dx) as usize;
                                    for (row, src) in rows
                                        .chunks_exact_mut(stride)
                                        .zip(pixels.chunks_exact(64).skip(skip))
                                    {
                                        for (dst, p) in row[left * 4..right * 4]
                                            .chunks_exact_mut(4)
                                            .zip(&src[offset..])
                                        {
                                            dst.copy_from_slice(&raster::straight8(p.components()));
                                        }
                                    }
                                }
                                Ok(())
                            })?;
                    } else {
                        rgba.par_chunks_mut(w as usize * 4)
                            .enumerate()
                            .try_for_each(|(dy, row)| -> Result<()> {
                                check(token)?;
                                for (out, pixel) in row
                                    .chunks_exact_mut(4)
                                    .zip(layer.read_local_row(x, y + dy as i64, w)?)
                                {
                                    out.copy_from_slice(&raster::straight8(pixel.components()));
                                }
                                Ok(())
                            })?;
                    }
                    let mut data = Vec::new();
                    use image::{
                        ImageEncoder,
                        codecs::png::{CompressionType, FilterType, PngEncoder},
                    };
                    PngEncoder::new_with_quality(&mut data, CompressionType::Fast, FilterType::Sub)
                        .write_image(&rgba, w, h, image::ExtendedColorType::Rgba8)?;
                    Ok(data)
                })
                .collect::<Result<Vec<_>>>()?;
            for ((path, ..), data) in batch.iter().zip(encoded) {
                check(token)?;
                zip.start_file(
                    path.as_str(),
                    options
                        .compression_method(CompressionMethod::Stored)
                        .large_file(true),
                )?;
                zip.write_all(&data)?;
            }
        }
        Ok(())
    };
    let preview = if u64::from(snapshot.width) * u64::from(snapshot.height) <= 32 * 1024 * 1024
        && rasters.len() >= 8
    {
        let (layers, preview) = rayon::join(write_layers, merged);
        layers?;
        preview?
    } else {
        write_layers()?;
        merged()?
    };
    for _ in open_groups {
        xml.push_str("</stack>");
    }
    xml.push_str("</stack></image>");
    if xml.len() > 1024 * 1024 {
        return Err(Error::Limit("stack XML bytes"));
    }
    let extended = snapshot
        .layers()
        .iter()
        .any(|l| l.adjustment_filter().is_some() || l.is_mask() || l.is_clipped() || l.white_extent() != (0, 0));
    zip.start_file(
        if extended {
            "drawverse/stack.xml"
        } else {
            "stack.xml"
        },
        options,
    )?;
    zip.write_all(xml.as_bytes())?;
    zip.start_file("drawverse/depth.txt", options)?;
    zip.write_all(snapshot.bit_depth.to_string().as_bytes())?;
    zip.start_file("drawverse/dpi.txt", options)?;
    zip.write_all(snapshot.dpi.to_string().as_bytes())?;
    if extended {
        let fallback=format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><image w=\"{}\" h=\"{}\" version=\"0.0.6\" xmlns:dv=\"urn:drawverse:layers:1\" dv:editable=\"2\"><stack><layer name=\"DrawVerse 合成预览\" src=\"mergedimage.png\"/></stack></image>",snapshot.width,snapshot.height);
        zip.start_file("stack.xml", options)?;
        zip.write_all(fallback.as_bytes())?;
    }
    zip.start_file("mergedimage.png", options.compression_method(CompressionMethod::Stored))?;
    zip.write_all(&preview)?;
    let scale = (256f64 / f64::from(snapshot.width.max(snapshot.height))).min(1.);
    let frame = CpuRenderer
        .render(
            snapshot,
            RenderRequest {
                region: Region {
                    x: 0.,
                    y: 0.,
                    width: f64::from(snapshot.width),
                    height: f64::from(snapshot.height),
                },
                width: (f64::from(snapshot.width) * scale).round().max(1.) as u32,
                height: (f64::from(snapshot.height) * scale).round().max(1.) as u32,
                format: PixelFormat::LinearRgba32F,
            },
            token,
        )
        .map_err(|e| match e {
            paint_render::RenderError::Cancelled => Error::Cancelled,
            _ => Error::Limit("thumbnail render"),
        })?;
    let FramePixels::Linear(pixels) = frame.pixels else {
        unreachable!()
    };
    let bytes: Vec<u8> = pixels.into_iter().flat_map(raster::straight8).collect();
    zip.start_file("Thumbnails/thumbnail.png", options)?;
    raster::png(&mut zip, &bytes, frame.width, frame.height)?;
    check(token)?;
    if let Some(dir)=replay {
        let mut files=Vec::new();
        for item in std::fs::read_dir(dir)? {
            let item=item?;
            let name=item.file_name();
            let name=name.to_string_lossy();
            if name.starts_with("dv-") && name.ends_with(".jpg") && item.file_type()?.is_file() {
                files.push(item.path());
            }
        }
        files.sort();
        if !files.is_empty() {
            zip.start_file("drawverse/replay.bin",options.compression_method(CompressionMethod::Stored).large_file(true))?;
            zip.write_all(b"DVR1")?;
            zip.write_all(&(files.len() as u64).to_le_bytes())?;
            for path in files {
                check(token)?;
                let bytes=std::fs::read(path)?;
                zip.write_all(&(bytes.len() as u64).to_le_bytes())?;
                zip.write_all(&bytes)?;
            }
        }
    }
    zip.finish()?;
    Ok(())
}

fn standard_blend(mode: paint_core::BlendMode) -> &'static str {
    use paint_core::BlendMode::*;
    match mode {
        Multiply => "svg:multiply",
        Screen => "svg:screen",
        Overlay => "svg:overlay",
        Darken => "svg:darken",
        Lighten => "svg:lighten",
        ColorDodge => "svg:color-dodge",
        ColorBurn => "svg:color-burn",
        HardLight => "svg:hard-light",
        SoftLight => "svg:soft-light",
        Difference => "svg:difference",
        Color => "svg:color",
        Luminosity => "svg:luminosity",
        Hue => "svg:hue",
        Saturation => "svg:saturation",
        _ => "svg:src-over",
    }
}
fn parse_blend(name: &str) -> Result<paint_core::BlendMode> {
    use paint_core::BlendMode::*;
    Ok(match name {
        "svg:src-over" => Normal,
        "svg:multiply" => Multiply,
        "svg:screen" => Screen,
        "svg:overlay" => Overlay,
        "svg:darken" => Darken,
        "svg:lighten" => Lighten,
        "svg:color-dodge" => ColorDodge,
        "svg:color-burn" => ColorBurn,
        "svg:hard-light" => HardLight,
        "svg:soft-light" => SoftLight,
        "svg:difference" => Difference,
        "svg:color" => Color,
        "svg:luminosity" => Luminosity,
        "svg:hue" => Hue,
        "svg:saturation" => Saturation,
        _ => {
            return Err(Error::Unsupported(
                "layer blend/compositing operator".into(),
            ))
        }
    })
}

pub fn extract_replay(path:&std::path::Path,dir:&std::path::Path,token:&CancellationToken)->Result<()> {
    let mut zip=ZipArchive::new(std::io::BufReader::new(std::fs::File::open(path)?))?;
    let Ok(mut stream)=zip.by_name("drawverse/replay.bin") else {return Ok(())};
    let mut magic=[0;4];
    stream.read_exact(&mut magic)?;
    if &magic!=b"DVR1" || stream.compression()!=CompressionMethod::Stored {return Err(Error::Invalid("replay format"));}
    let mut field=[0;8];
    stream.read_exact(&mut field)?;
    let count=u64::from_le_bytes(field);
    if count>1_000_000 {return Err(Error::Limit("replay frame count"));}
    for i in 0..count {
        check(token)?;
        stream.read_exact(&mut field)?;
        let len=u64::from_le_bytes(field);
        if !(4..=64*1024*1024).contains(&len){return Err(Error::Invalid("replay frame size"));}
        let mut bytes=vec![0;len as usize];
        stream.read_exact(&mut bytes)?;
        if !bytes.starts_with(&[255,216]) {return Err(Error::Invalid("replay JPEG"));}
        let filename=format!("dv-{i:013}-00000000-0000-0000-0000-000000000000.jpg");
        std::fs::File::create_new(dir.join(filename))?.write_all(&bytes)?;
    }
    Ok(())
}
