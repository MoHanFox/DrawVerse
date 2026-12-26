use crate::{
    api::*,
    error::{boundary, ApiError},
    pointers, runtime,
    session::Operation,
};
use paint_render::{CachedCpuRenderer, FramePixels, PixelFormat, Region, RenderRequest, Renderer};

/// ABI 1.63: shared immutable resident presentation metadata (move or liquify).
/// # Safety
/// Follow paint_session_liquify_preview_info's caller-memory contract.
#[no_mangle]
pub unsafe extern "C" fn paint_session_resident_preview_info(
    core: *mut PaintCore,
    session: *mut PaintSession,
    out_info: *mut PaintResidentPreviewInfo,
) -> PaintStatus {
    unsafe { paint_session_liquify_preview_info(core, session, out_info) }
}

/// ABI 1.63: shared resident mesh/assets, with the ABI 1.62 packet format.
/// # Safety
/// Follow paint_session_read_liquify_preview's capacity and lifetime contract.
#[no_mangle]
pub unsafe extern "C" fn paint_session_read_resident_preview(
    core: *mut PaintCore,
    session: *mut PaintSession,
    generation: u64,
    revision: u64,
    source_id: u64,
    kind: u32,
    buffer: *mut u8,
    capacity: u64,
    out_required: *mut u64,
) -> PaintStatus {
    unsafe {
        paint_session_read_liquify_preview(
            core,
            session,
            generation,
            revision,
            source_id,
            kind,
            buffer,
            capacity,
            out_required,
        )
    }
}

pub(crate) fn preview_assets(
    source: &paint_core::ResidentPreviewSource,
) -> crate::error::ApiResult<Vec<u8>> {
    encode_preview_assets(source, None, &paint_task::CancellationToken::default())
}

pub(crate) fn move_preview_assets(
    source: &paint_core::ResidentPreviewSource,
    display_scale: f64,
) -> crate::error::ApiResult<Vec<u8>> {
    move_preview_assets_cancellable(
        source,
        display_scale,
        &paint_task::CancellationToken::default(),
    )
}

pub(crate) fn move_preview_assets_cancellable(
    source: &paint_core::ResidentPreviewSource,
    display_scale: f64,
    cancel: &paint_task::CancellationToken,
) -> crate::error::ApiResult<Vec<u8>> {
    encode_preview_assets(source, Some(display_scale), cancel)
}

fn encode_preview_assets(
    source: &paint_core::ResidentPreviewSource,
    sampled: Option<f64>,
    cancel: &paint_task::CancellationToken,
) -> crate::error::ApiResult<Vec<u8>> {
    let mut output = Vec::new();
    let mut images = Vec::new();
    for image in [&source.image, &source.below, &source.above] {
        // An empty split is identically transparent at every UV. Avoid both
        // compositing and transferring a full-canvas transparent GPU texture.
        if sampled.is_some() && image.visible_pixel_layers().is_empty() {
            output.extend(1_u32.to_le_bytes());
            output.extend(1_u32.to_le_bytes());
            images.push(vec![0; 4]);
            continue;
        }
        let scale = (f64::from(paint_render::MOVE_PREVIEW_MAX_EDGE)
            / image.width.max(image.height) as f64)
            .min(1.)
            .min(sampled.unwrap_or(1.));
        let width = (image.width as f64 * scale).ceil().max(1.) as u32;
        let height = (image.height as f64 * scale).ceil().max(1.) as u32;
        output.extend(width.to_le_bytes());
        output.extend(height.to_le_bytes());
        let request = RenderRequest {
            region: Region {
                x: 0.,
                y: 0.,
                width: image.width as f64,
                height: image.height as f64,
            },
            width,
            height,
            format: PixelFormat::SrgbRgba8Premultiplied,
        };
        let frame = if sampled.is_some() {
            paint_render::render_sampled_preview(image, request, cancel)
        } else {
            CachedCpuRenderer::default().render(image, request, cancel)
        }
        .map_err(|e| ApiError::new(PAINT_IO_ERROR, e.to_string()))?;
        let FramePixels::Srgb(bytes) = frame.pixels else {
            return Err(ApiError::internal());
        };
        images.push(bytes);
    }
    for bytes in images {
        output.extend(bytes);
    }
    Ok(output)
}

/// Build a display-only texture packet at caller-negotiated device/memory limits.
/// Chunking bounds renderer scratch space without bounding the complete texture.
pub(crate) fn transform_preview_assets(
    source: &paint_core::ResidentPreviewSource,
    max_edge: u32,
    max_bytes: u64,
) -> crate::error::ApiResult<Vec<u8>> {
    if max_edge == 0 || max_edge > i32::MAX as u32 || max_bytes < 36 {
        return Err(ApiError::invalid("transform texture limits"));
    }
    let images = [&source.image, &source.below, &source.above];
    let dimensions = images.map(|image| {
        if image.visible_pixel_layers().is_empty() {
            (1, 1)
        } else {
            (image.width, image.height)
        }
    });
    let sizes = transform_texture_sizes(dimensions, max_edge, max_bytes)?;
    let total = 24
        + sizes
            .iter()
            .map(|&(w, h)| u64::from(w) * u64::from(h) * 4)
            .sum::<u64>();
    let length = usize::try_from(total)
        .map_err(|_| ApiError::new(PAINT_LIMIT_EXCEEDED, "transform address space"))?;
    let mut output = Vec::new();
    output
        .try_reserve_exact(length)
        .map_err(|_| ApiError::new(PAINT_LIMIT_EXCEEDED, "transform texture allocation"))?;
    output.resize(length, 0);
    let cancel = paint_task::CancellationToken::default();
    let renderer = CachedCpuRenderer::default();
    let mut offset = 24;
    for (i, (image, &(width, height))) in images.iter().zip(&sizes).enumerate() {
        output[i * 8..i * 8 + 4].copy_from_slice(&width.to_le_bytes());
        output[i * 8 + 4..i * 8 + 8].copy_from_slice(&height.to_le_bytes());
        if dimensions[i] != (1, 1) || !image.visible_pixel_layers().is_empty() {
            // Render bounded strips; no new full-frame limit or point-sampling proxy.
            let chunk_width = width.min(paint_render::MAX_OUTPUT_EDGE);
            let chunk_height = height
                .min(paint_render::MAX_OUTPUT_EDGE)
                .min((paint_render::MAX_OUTPUT_PIXELS / u64::from(chunk_width)) as u32);
            for y in (0..height).step_by(chunk_height as usize) {
                for x in (0..width).step_by(chunk_width as usize) {
                    let w = chunk_width.min(width - x);
                    let h = chunk_height.min(height - y);
                    let sx = f64::from(image.width) / f64::from(width);
                    let sy = f64::from(image.height) / f64::from(height);
                    let request = RenderRequest {
                        region: Region {
                            x: f64::from(x) * sx,
                            y: f64::from(y) * sy,
                            width: f64::from(w) * sx,
                            height: f64::from(h) * sy,
                        },
                        width: w,
                        height: h,
                        format: PixelFormat::SrgbRgba8Premultiplied,
                    };
                    let frame = paint_render::render_native_preview(image, request, &cancel)
                        .and_then(|native| match native {
                            Some(frame) => Ok(frame),
                            None => renderer.render(image, request, &cancel),
                        })
                        .map_err(|e| ApiError::new(PAINT_IO_ERROR, e.to_string()))?;
                    let FramePixels::Srgb(bytes) = frame.pixels else {
                        return Err(ApiError::internal());
                    };
                    for row in 0..h as usize {
                        let target =
                            offset + ((y as usize + row) * width as usize + x as usize) * 4;
                        let from = row * w as usize * 4;
                        output[target..target + w as usize * 4]
                            .copy_from_slice(&bytes[from..from + w as usize * 4]);
                    }
                }
            }
        }
        offset += width as usize * height as usize * 4;
    }
    Ok(output)
}

fn transform_texture_sizes(
    dimensions: [(u32, u32); 3],
    max_edge: u32,
    max_bytes: u64,
) -> crate::error::ApiResult<[(u32, u32); 3]> {
    let mut scale = 1_f64;
    for (w, h) in dimensions {
        scale = scale.min(f64::from(max_edge) / f64::from(w.max(h)));
    }
    let at = |s: f64| {
        dimensions.map(|(w, h)| {
            (
                (f64::from(w) * s).floor().max(1.) as u32,
                (f64::from(h) * s).floor().max(1.) as u32,
            )
        })
    };
    let fits = |sizes: [(u32, u32); 3]| {
        24_u128
            + sizes
                .iter()
                .map(|&(w, h)| u128::from(w) * u128::from(h) * 4)
                .sum::<u128>()
            <= u128::from(max_bytes)
    };
    if !fits(at(0.)) {
        return Err(ApiError::new(
            PAINT_LIMIT_EXCEEDED,
            "transform texture budget",
        ));
    }
    if !fits(at(scale)) {
        let (mut low, mut high) = (0., scale);
        for _ in 0..64 {
            let middle = (low + high) * 0.5;
            if fits(at(middle)) {
                low = middle;
            } else {
                high = middle;
            }
        }
        scale = low;
    }
    Ok(at(scale))
}

/// ABI1.90: opt-in source texture limits; old resident packets remain unchanged.
/// # Safety
/// Caller-memory capacity/lifetime contract is identical to read_resident_preview.
#[no_mangle]
pub unsafe extern "C" fn paint_session_read_transform_preview_assets(
    core: *mut PaintCore,
    session: *mut PaintSession,
    generation: u64,
    source_id: u64,
    max_edge: u32,
    max_bytes: u64,
    buffer: *mut u8,
    capacity: u64,
    out_required: *mut u64,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::write(out_required, 0)?;
        let session = runtime::registry()?.session(core, session)?;
        let publication = session.publication();
        publication
            .resident_preview
            .as_ref()
            .ok_or_else(|| ApiError::new(PAINT_NOT_FOUND, "pixel preview"))?;
        if publication.info.document_generation != generation {
            return Err(ApiError::new(PAINT_BUSY, "transform source replaced"));
        }
        let source = publication
            .resident_source(source_id)
            .ok_or_else(|| ApiError::new(PAINT_BUSY, "transform source replaced"))?;
        pointers::copy_buffer(
            &session.transform_source_assets(&source, max_edge, max_bytes)?,
            buffer,
            capacity,
            out_required,
        )
    })
}

pub(crate) fn preview_selection(
    source: &paint_core::ResidentPreviewSource,
) -> crate::error::ApiResult<Vec<u8>> {
    if !source.selected {
        return Err(ApiError::new(PAINT_NOT_FOUND, "no resident selection"));
    }
    let (dw, dh) = (source.below.width, source.below.height);
    let scale = (2048. / f64::from(dw.max(dh))).min(1.);
    let (width, height) = (
        (f64::from(dw) * scale).ceil().max(1.) as u32,
        (f64::from(dh) * scale).ceil().max(1.) as u32,
    );
    let mut bytes = Vec::with_capacity(24 + (width * height) as usize);
    bytes.extend(width.to_le_bytes());
    bytes.extend(height.to_le_bytes());
    let [x, y, w, h] = source.bounds;
    for value in [
        -(x as f32) / w as f32,
        -(y as f32) / h as f32,
        dw as f32 / w as f32,
        dh as f32 / h as f32,
    ] {
        bytes.extend(value.to_le_bytes());
    }
    let (sx, sy) = (
        f64::from(dw) / f64::from(width),
        f64::from(dh) / f64::from(height),
    );
    let mut row = vec![0_f32; width as usize];
    for y in 0..height {
        source.image.selection().coverage_samples(
            sx * 0.5,
            (f64::from(y) + 0.5) * sy,
            sx,
            &mut row,
        );
        bytes.extend(row.iter().map(|v| (v.clamp(0., 1.) * 255.).round() as u8));
    }
    Ok(bytes)
}

/// ABI 1.62: immutable mesh-only preview metadata, or NOT_FOUND for the pixel path.
/// # Safety
/// Valid serialized handles and an initialized writable sized output are required.
#[no_mangle]
pub unsafe extern "C" fn paint_session_liquify_preview_info(
    core: *mut PaintCore,
    session: *mut PaintSession,
    out_info: *mut PaintLiquifyPreviewInfo,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::sized_pointer(out_info)?;
        let publication = runtime::registry()?.session(core, session)?.publication();
        let preview = publication
            .resident_preview
            .as_ref()
            .ok_or_else(|| ApiError::new(PAINT_NOT_FOUND, "pixel preview"))?;
        pointers::write(
            out_info,
            PaintLiquifyPreviewInfo {
                struct_size: std::mem::size_of::<PaintLiquifyPreviewInfo>() as u32,
                focus: u32::from(preview.focus)
                    | (u32::from(preview.forward) << 1)
                    | if preview.source.selected {
                        PAINT_RESIDENT_PREVIEW_SELECTED
                    } else {
                        0
                    },
                document_generation: publication.info.document_generation,
                revision: preview.revision,
                source_id: preview.source.id,
                columns: preview.columns,
                rows: preview.rows,
                document_width: preview.source.below.width,
                document_height: preview.source.below.height,
            },
        )
    })
}

/// ABI 1.62: kind 0 = LE f32 x/y/u/v vertices; kind 1 = six LE u32 image
/// dimensions followed by three tightly packed sRGB premultiplied RGBA8 images.
/// ABI 1.77: kind 2 = LE u32 width/height, four LE f32 identity UV coefficients,
/// then width*height R8 destination selection coverage (only with the selected flag).
/// ABI 1.78: kind 3 = LE u64 alternate source ID followed by its kind-1 static assets.
/// ABI 1.91: kind 4 = alternate/identity source IDs (two LE u64, zero if absent).
/// Full-resolution transform reads accept either source in the active pair.
/// Mesh reads require the exact revision; static assets only require source/generation.
/// Capacity probes write required only; insufficient buffers never receive partial bytes.
/// # Safety
/// Follow the caller-memory contract. The output buffer and required must not overlap.
#[no_mangle]
pub unsafe extern "C" fn paint_session_read_liquify_preview(
    core: *mut PaintCore,
    session: *mut PaintSession,
    generation: u64,
    revision: u64,
    source_id: u64,
    kind: u32,
    buffer: *mut u8,
    capacity: u64,
    out_required: *mut u64,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::write(out_required, 0)?;
        let session = runtime::registry()?.session(core, session)?;
        let publication = session.publication();
        let preview = publication
            .resident_preview
            .as_ref()
            .ok_or_else(|| ApiError::new(PAINT_NOT_FOUND, "pixel preview"))?;
        if publication.info.document_generation != generation
            || publication.resident_source(source_id).is_none()
            || kind == 0 && (preview.revision != revision || preview.source.id != source_id)
        {
            return Err(ApiError::new(PAINT_BUSY, "liquify preview replaced"));
        }
        match kind {
            0 => {
                let needed = preview.vertices.len() as u64 * 16;
                pointers::write(out_required, needed)?;
                if capacity < needed {
                    return Err(ApiError::new(PAINT_BUFFER_TOO_SMALL, "buffer too small"));
                }
                let bytes = preview
                    .vertices
                    .iter()
                    .flatten()
                    .flat_map(|f| f.to_le_bytes())
                    .collect::<Vec<_>>();
                pointers::copy_buffer(&bytes, buffer, capacity, out_required)
            }
            1 => pointers::copy_buffer(
                &if source_id == preview.source.id {
                    session.resident_assets(preview)?
                } else {
                    session.resident_source_assets(
                        &publication
                            .resident_source(source_id)
                            .expect("validated source"),
                    )?
                },
                buffer,
                capacity,
                out_required,
            ),
            2 => pointers::copy_buffer(
                &session.resident_selection(preview)?,
                buffer,
                capacity,
                out_required,
            ),
            3 => {
                let (id, assets) = session.resident_alternate_assets(source_id)?;
                let needed = 8 + assets.len() as u64;
                pointers::write(out_required, needed)?;
                if capacity < needed {
                    return Err(ApiError::new(PAINT_BUFFER_TOO_SMALL, "buffer too small"));
                }
                let mut packet = Vec::with_capacity(needed as usize);
                packet.extend(id.to_le_bytes());
                packet.extend_from_slice(&assets);
                pointers::copy_buffer(&packet, buffer, capacity, out_required)
            }
            4 => {
                let mut packet = Vec::with_capacity(16);
                let sources = publication.transform_sources.as_ref();
                let alternate = sources
                    .and_then(|sources| sources.iter().find(|source| source.id != source_id))
                    .map_or(0, |source| source.id);
                let identity = sources.map_or(0, |sources| sources[1].id);
                packet.extend(alternate.to_le_bytes());
                packet.extend(identity.to_le_bytes());
                pointers::copy_buffer(&packet, buffer, capacity, out_required)
            }
            _ => Err(ApiError::invalid("liquify preview packet kind")),
        }
    })
}
/// ABI 1.21: begin/preview/reset/cancel/commit a single atomic liquify transaction.
/// Only DAB requires a descriptor. All other actions require null. OK means queued.
/// # Safety
/// Provide initialized readable descriptor/points, writable nonoverlapping sequence and valid
/// serialized core/session ownership. Input is copied, never retained. No callbacks may reenter.
#[no_mangle]
pub unsafe extern "C" fn paint_session_liquify(
    core: *mut PaintCore,
    session: *mut PaintSession,
    kind: u32,
    dab: *const PaintLiquifyDab,
    out_sequence: *mut u64,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::write(out_sequence, 0)?;
        runtime::outside_callback()?;
        if kind > PAINT_LIQUIFY_BEGIN_DEFERRED {
            return Err(ApiError::invalid("liquify action"));
        }
        let options = if kind == PAINT_LIQUIFY_DAB {
            let value = pointers::read_sized(dab)?;
            if value.pressure_enabled > 1 || value.reserved != 0 || value.reserved_tail != [0; 3] {
                return Err(ApiError::invalid("liquify flags/reserved"));
            }
            pointers::sized_pointer(&value.from)?;
            pointers::sized_pointer(&value.to)?;
            let model = paint_core::LiquifyDab {
                tool: value.tool,
                radius: value.radius,
                strength: value.strength,
                density: value.density,
                speed: value.speed,
                pressure_enabled: value.pressure_enabled != 0,
                from: crate::point(value.from)?,
                to: crate::point(value.to)?,
                elapsed_ms: value.elapsed_ms,
            };
            model.validate()?;
            Some(model)
        } else {
            if !dab.is_null() {
                return Err(ApiError::invalid("unexpected liquify descriptor"));
            }
            None
        };
        let sequence = runtime::registry()?
            .session(core, session)?
            .submit(Operation::Liquify(kind, options))?;
        pointers::write(out_sequence, sequence)
    })
}

#[cfg(test)]
#[path = "tests/liquify_api_move_asset_tests.rs"]
mod move_asset_tests;
