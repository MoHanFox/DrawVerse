use crate::{
    api::*,
    error::{boundary, ApiError, ApiResult},
    pointers, runtime,
    session::Operation,
};
use paint_core::{BlendMode, LayerAppearance};
use std::mem::size_of;

/// ABI 1.80: prepare one normalized move target set off the document actor. The
/// request ID is owned by the caller and repeated in the immutable result.
/// # Safety
/// Valid session handles, 1–4096 readable unique IDs and writable sequence are required.
#[no_mangle]
pub unsafe extern "C" fn paint_session_prepare_layer_move(
    core: *mut PaintCore,
    session: *mut PaintSession,
    ids: *const u64,
    count: u32,
    display_scale: f64,
    request_id: u64,
    out_sequence: *mut u64,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::write(out_sequence, 0)?;
        runtime::outside_callback()?;
        if count == 0
            || count > 4096
            || request_id == 0
            || !display_scale.is_finite()
            || !(0. < display_scale && display_scale <= 16.)
        {
            return Err(ApiError::invalid("move preparation arguments"));
        }
        let ids = pointers::layer_ids(ids, count)?;
        if ids.contains(&0)
            || ids
                .iter()
                .copied()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                != ids.len()
        {
            return Err(ApiError::invalid("move preparation target IDs"));
        }
        let sequence = runtime::registry()?
            .session(core, session)?
            .prepare_layer_move(ids, request_id, display_scale)?;
        pointers::write(out_sequence, sequence)
    })
}

/// ABI 1.80: invalidate any queued or completed move preparation.
/// # Safety
/// Valid session handles and writable nonoverlapping sequence are required.
#[no_mangle]
pub unsafe extern "C" fn paint_session_clear_layer_move_preparation(
    core: *mut PaintCore,
    session: *mut PaintSession,
    out_sequence: *mut u64,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::write(out_sequence, 0)?;
        runtime::outside_callback()?;
        let sequence = runtime::registry()?
            .session(core, session)?
            .clear_layer_move_preparation()?;
        pointers::write(out_sequence, sequence)
    })
}

/// ABI 1.80: exact current background move preparation metadata.
/// # Safety
/// Provide an initialized writable sized output.
#[no_mangle]
pub unsafe extern "C" fn paint_session_move_preparation_info(
    core: *mut PaintCore,
    session: *mut PaintSession,
    out_info: *mut PaintMovePreparationInfo,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::sized_pointer(out_info)?;
        let session = runtime::registry()?.session(core, session)?;
        let preparation = session
            .move_preparation()
            .ok_or_else(|| ApiError::new(PAINT_NOT_FOUND, "no current move preparation"))?;
        let source = preparation.source.as_ref();
        pointers::write(
            out_info,
            PaintMovePreparationInfo {
                struct_size: size_of::<PaintMovePreparationInfo>() as u32,
                flags: PAINT_MOVE_PREPARATION_READY
                    | if source.is_some() {
                        PAINT_MOVE_PREPARATION_SOURCE
                    } else {
                        0
                    },
                width: source.map_or(0, |source| source.below.width),
                height: source.map_or(0, |source| source.below.height),
                request_id: preparation.request_id,
                document_generation: preparation.generation,
                revision: preparation.revision,
                layer_id: preparation.ids[0],
                source_id: source.map_or(0, |source| source.id),
            },
        )
    })
}

/// ABI 1.80: kind 1 copies the prepared three-image move packet.
/// # Safety
/// Follow the standard nonoverlapping caller-buffer contract.
#[no_mangle]
pub unsafe extern "C" fn paint_session_read_move_preparation(
    core: *mut PaintCore,
    session: *mut PaintSession,
    generation: u64,
    request_id: u64,
    source_id: u64,
    kind: u32,
    buffer: *mut u8,
    capacity: u64,
    out_required: *mut u64,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::write(out_required, 0)?;
        if kind != 1 {
            return Err(ApiError::invalid("move preparation packet kind"));
        }
        let bytes = runtime::registry()?
            .session(core, session)?
            .move_preparation_assets(generation, request_id, source_id)?;
        pointers::copy_buffer(&bytes, buffer, capacity, out_required)
    })
}

/// ABI 1.63: begin (id), pick-and-begin (x/y), absolute update, final commit or cancel.
/// BEGIN/PICK_DEFERRED request shared resident presentation where exactly supported.
/// Updates never write history. COMMIT includes the final delta. OK means queued.
/// # Safety
/// Valid serialized handles and writable nonoverlapping sequence are required.
#[no_mangle]
pub unsafe extern "C" fn paint_session_layer_move(
    core: *mut PaintCore,
    session: *mut PaintSession,
    kind: u32,
    layer_id: u64,
    x: i32,
    y: i32,
    out_sequence: *mut u64,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::write(out_sequence, 0)?;
        runtime::outside_callback()?;
        if kind > PAINT_LAYER_MOVE_CANCEL
            || x.unsigned_abs() > paint_core::MAX_DIMENSION
            || y.unsigned_abs() > paint_core::MAX_DIMENSION
            || matches!(kind, PAINT_LAYER_MOVE_PICK | PAINT_LAYER_MOVE_PICK_DEFERRED)
                && (x < 0 || y < 0)
            || matches!(
                kind,
                PAINT_LAYER_MOVE_BEGIN | PAINT_LAYER_MOVE_BEGIN_DEFERRED | PAINT_LAYER_MOVE_CANCEL
            ) && (x != 0 || y != 0)
        {
            return Err(ApiError::invalid("layer move arguments"));
        }
        let sequence = runtime::registry()?
            .session(core, session)?
            .submit(Operation::LayerMove(kind, layer_id, x, y))?;
        pointers::write(out_sequence, sequence)
    })
}

/// ABI 1.67: begin one move session for copied layer/group IDs. Existing UPDATE/COMMIT/CANCEL apply.
/// # Safety
/// Owned serialized handles, count readable IDs and writable nonoverlapping sequence.
#[no_mangle]
pub unsafe extern "C" fn paint_session_begin_layer_moves(
    core: *mut PaintCore,
    session: *mut PaintSession,
    ids: *const u64,
    count: u32,
    deferred: u32,
    out_sequence: *mut u64,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::write(out_sequence, 0)?;
        runtime::outside_callback()?;
        if count == 0 || count > 4096 || deferred > 1 {
            return Err(ApiError::invalid("layer move targets/flags"));
        }
        let ids = pointers::layer_ids(ids, count)?;
        if ids.contains(&0)
            || ids
                .iter()
                .copied()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                != ids.len()
        {
            return Err(ApiError::invalid("layer move target IDs"));
        }
        let sequence = runtime::registry()?
            .session(core, session)?
            .submit(Operation::LayerMoves(ids, deferred != 0))?;
        pointers::write(out_sequence, sequence)
    })
}

/// ABI 1.24: asynchronously select the top visible content pixel at document coordinates.
/// Optional translation is a single normal history entry. Empty pixels are no-ops;
/// position-locked layers can be selected but remain stationary. No caller memory is retained.
/// # Safety
/// Provide writable sequence and follow session lifetime and destruction contracts.
#[no_mangle]
pub unsafe extern "C" fn paint_session_pick_layer(
    core: *mut PaintCore,
    session: *mut PaintSession,
    x: u32,
    y: u32,
    dx: i32,
    dy: i32,
    out_sequence: *mut u64,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::write(out_sequence, 0)?;
        runtime::outside_callback()?;
        if dx.unsigned_abs() > paint_core::MAX_DIMENSION
            || dy.unsigned_abs() > paint_core::MAX_DIMENSION
        {
            return Err(ApiError::invalid("invalid layer translation"));
        }
        let sequence = runtime::registry()?
            .session(core, session)?
            .submit(Operation::PickLayer(x, y, dx, dy))?;
        pointers::write(out_sequence, sequence)
    })
}

/// ABI 1.5: hierarchy metadata from the same immutable publication as layer_info.
/// # Safety
/// Initialize the output DTO and follow session/publication ownership contracts.
#[no_mangle]
pub unsafe extern "C" fn paint_session_layer_hierarchy(
    core: *mut PaintCore,
    session: *mut PaintSession,
    publication: u64,
    layer_id: u64,
    out: *mut PaintLayerHierarchy,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::reset_sized(
            out,
            PaintLayerHierarchy {
                struct_size: size_of::<PaintLayerHierarchy>() as u32,
                ..Default::default()
            },
        )?;
        let state = runtime::registry()?.session(core, session)?.publication();
        if state.info.publication != publication {
            return Err(ApiError::new(PAINT_BUSY, "publication changed"));
        }
        let layer = state
            .layers
            .iter()
            .find(|l| l.info.layer_id == layer_id)
            .ok_or_else(|| ApiError::new(PAINT_NOT_FOUND, "layer not found"))?;
        pointers::write(out, layer.hierarchy)
    })
}
/// ABI 1.5: FIFO group operation. Name bytes are copied before return.
/// # Safety
/// Initialize request size, keep name alive for this call and provide writable sequence.
#[no_mangle]
pub unsafe extern "C" fn paint_session_group(
    core: *mut PaintCore,
    session: *mut PaintSession,
    request: *const PaintGroupRequest,
    out_sequence: *mut u64,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::write(out_sequence, 0)?;
        runtime::outside_callback()?;
        let value = pointers::read_sized(request)?;
        if value.layer_id == 0 {
            return Err(ApiError::invalid("group operation needs explicit layer"));
        }
        let operation = match value.kind {
            PAINT_GROUP_MASK_LINK
                if value.parent_id <= 1 && value.name.is_null() && value.name_length == 0 =>
            {
                Operation::MaskLink(value.layer_id, value.parent_id != 0)
            }
            PAINT_GROUP_RENAME_LAYER if value.parent_id == 0 => Operation::RenameLayer(
                value.layer_id,
                pointers::utf8(value.name, value.name_length)?,
            ),
            PAINT_GROUP_WRAP if value.parent_id == 0 => Operation::Group(
                value.layer_id,
                pointers::utf8(value.name, value.name_length)?,
            ),
            PAINT_GROUP_UNGROUP
                if value.parent_id == 0 && value.name.is_null() && value.name_length == 0 =>
            {
                Operation::Ungroup(value.layer_id)
            }
            PAINT_GROUP_REPARENT if value.name.is_null() && value.name_length == 0 => {
                Operation::Reparent(value.layer_id, value.parent_id)
            }
            _ => return Err(ApiError::invalid("invalid group request fields")),
        };
        let sequence = runtime::registry()?
            .session(core, session)?
            .submit(operation)?;
        pointers::write(out_sequence, sequence)
    })
}

/// ABI 1.4: background raw layer preview using reserved view slot 2 or 3.
/// Read via the existing frame_info/read_frame functions; disable via set_viewport.
/// # Safety
/// Follow initialized input DTO, output sequence and handle ownership contracts.
#[no_mangle]
pub unsafe extern "C" fn paint_session_set_layer_preview(
    core: *mut PaintCore,
    session: *mut PaintSession,
    layer_id: u64,
    viewport: *const PaintViewport,
    out_request: *mut u64,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::write(out_request, 0)?;
        runtime::outside_callback()?;
        if layer_id == 0 {
            return Err(ApiError::invalid("preview requires explicit layer"));
        }
        let view = pointers::read_sized(viewport)?;
        let request = runtime::registry()?
            .session(core, session)?
            .viewport_for_layer(view, layer_id)?;
        pointers::write(out_request, request)
    })
}
/// ABI 1.9: non-mutating full composite blend preview in view slot 0/1.
/// A regular set_viewport replaces/clears the override; requests retain normal generation semantics.
/// # Safety
/// Follow initialized viewport, writable output and session lifetime contracts.
#[no_mangle]
pub unsafe extern "C" fn paint_session_set_blend_preview(
    core: *mut PaintCore,
    session: *mut PaintSession,
    layer_id: u64,
    blend_mode: u32,
    viewport: *const PaintViewport,
    out_request: *mut u64,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::write(out_request, 0)?;
        runtime::outside_callback()?;
        let blend = BlendMode::from_id(blend_mode)?;
        let view = pointers::read_sized(viewport)?;
        let request = runtime::registry()?
            .session(core, session)?
            .blend_preview(view, layer_id, blend)?;
        pointers::write(out_request, request)
    })
}
pub(crate) fn dto(a: LayerAppearance) -> PaintLayerAppearance {
    PaintLayerAppearance {
        struct_size: size_of::<PaintLayerAppearance>() as u32,
        locks: a.locks,
        blend_mode: a.blend as u32,
        fill: a.fill,
        dissolve_seed: a.dissolve_seed,
        offset_x: a.offset_x,
        offset_y: a.offset_y,
        reserved: 0,
    }
}
fn model(a: PaintLayerAppearance) -> ApiResult<LayerAppearance> {
    if a.reserved != 0 {
        return Err(ApiError::invalid("layer appearance reserved fields"));
    }
    let value = LayerAppearance {
        advanced:[0;9],
        fill: a.fill,
        dissolve_seed: a.dissolve_seed,
        locks: a.locks,
        blend: BlendMode::from_id(a.blend_mode)?,
        offset_x: a.offset_x,
        offset_y: a.offset_y,
    };
    value.validate()?;
    Ok(value)
}
/// ABI 1.4: small immutable layer configuration query, tied to exact publication ID.
/// # Safety
/// Follow initialized output DTO, publication and ownership contracts in contracts/ffi/abi.md.
#[no_mangle]
pub unsafe extern "C" fn paint_session_layer_appearance(
    core: *mut PaintCore,
    session: *mut PaintSession,
    publication: u64,
    layer_id: u64,
    out: *mut PaintLayerAppearance,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::reset_sized(
            out,
            PaintLayerAppearance {
                struct_size: size_of::<PaintLayerAppearance>() as u32,
                ..Default::default()
            },
        )?;
        let state = runtime::registry()?.session(core, session)?.publication();
        if state.info.publication != publication {
            return Err(ApiError::new(PAINT_BUSY, "publication changed"));
        }
        let layer = state
            .layers
            .iter()
            .find(|l| l.info.layer_id == layer_id)
            .ok_or_else(|| ApiError::new(PAINT_NOT_FOUND, "layer not found"))?;
        pointers::write(out, dto(layer.appearance))
    })
}
/// ABI 1.4: FIFO appearance edit; validate/copy DTO before return, actor enforces locks.
/// # Safety
/// Follow valid initialized input, writable sequence and session ownership contracts.
#[no_mangle]
pub unsafe extern "C" fn paint_session_set_layer_appearance(
    core: *mut PaintCore,
    session: *mut PaintSession,
    layer_id: u64,
    options: *const PaintLayerAppearance,
    out_sequence: *mut u64,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::write(out_sequence, 0)?;
        runtime::outside_callback()?;
        let value = model(pointers::read_sized(options)?)?;
        let sequence = runtime::registry()?
            .session(core, session)?
            .submit(Operation::Appearance(layer_id, value))?;
        pointers::write(out_sequence, sequence)
    })
}
/// ABI 1.4: integer relative non-destructive content translation, checked by the actor.
/// # Safety
/// Follow writable sequence, session ownership and serialized destruction contracts.
#[no_mangle]
pub unsafe extern "C" fn paint_session_move_layer(
    core: *mut PaintCore,
    session: *mut PaintSession,
    layer_id: u64,
    dx: i32,
    dy: i32,
    out_sequence: *mut u64,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::write(out_sequence, 0)?;
        runtime::outside_callback()?;
        if dx.unsigned_abs() > paint_core::MAX_DIMENSION
            || dy.unsigned_abs() > paint_core::MAX_DIMENSION
        {
            return Err(ApiError::invalid("invalid layer translation"));
        }
        let sequence = runtime::registry()?
            .session(core, session)?
            .submit(Operation::Translate(layer_id, dx, dy))?;
        pointers::write(out_sequence, sequence)
    })
}

/// ABI 1.6: atomic subtree reorder/reparent; IDs and placement are copied immediately.
/// # Safety
/// Initialize input DTO and provide writable sequence; follow session ownership contract.
#[no_mangle]
pub unsafe extern "C" fn paint_session_drop_layer(
    core: *mut PaintCore,
    session: *mut PaintSession,
    request: *const PaintLayerDrop,
    out_sequence: *mut u64,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::write(out_sequence, 0)?;
        runtime::outside_callback()?;
        let r = pointers::read_sized(request)?;
        if r.layer_id == 0 || r.placement > 2 || (r.target_id == 0 && r.placement != 0) {
            return Err(ApiError::invalid("invalid layer drop request"));
        }
        let sequence = runtime::registry()?
            .session(core, session)?
            .submit(Operation::Drop(r.layer_id, r.target_id, r.placement))?;
        pointers::write(out_sequence, sequence)
    })
}

/// ABI 1.7: publication-consistent clipping flag and resolved same-parent base.
/// # Safety
/// Provide initialized writable DTO; follow publication and handle ownership contracts.
#[no_mangle]
pub unsafe extern "C" fn paint_session_layer_clipping(
    core: *mut PaintCore,
    session: *mut PaintSession,
    publication: u64,
    layer_id: u64,
    out: *mut PaintLayerClipping,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::reset_sized(
            out,
            PaintLayerClipping {
                struct_size: size_of::<PaintLayerClipping>() as u32,
                ..Default::default()
            },
        )?;
        let state = runtime::registry()?.session(core, session)?.publication();
        if state.info.publication != publication {
            return Err(ApiError::new(PAINT_BUSY, "publication changed"));
        }
        let layer = state
            .layers
            .iter()
            .find(|l| l.info.layer_id == layer_id)
            .ok_or_else(|| ApiError::new(PAINT_NOT_FOUND, "layer not found"))?;
        pointers::write(out, layer.clipping)
    })
}
/// ABI 1.7: FIFO clipping edit. base_layer_id must be 0; actor resolves adjacency.
/// # Safety
/// Initialize input DTO and writable sequence; follow session ownership contracts.
#[no_mangle]
pub unsafe extern "C" fn paint_session_set_layer_clipping(
    core: *mut PaintCore,
    session: *mut PaintSession,
    layer_id: u64,
    options: *const PaintLayerClipping,
    out_sequence: *mut u64,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::write(out_sequence, 0)?;
        runtime::outside_callback()?;
        let value = pointers::read_sized(options)?;
        if layer_id == 0 || value.enabled > 1 || value.base_layer_id != 0 {
            return Err(ApiError::invalid("invalid clipping edit"));
        }
        let sequence = runtime::registry()?
            .session(core, session)?
            .submit(Operation::Clipping(layer_id, value.enabled == 1))?;
        pointers::write(out_sequence, sequence)
    })
}

/// ABI 1.14: atomically wrap selected subtrees in one new group.
/// # Safety
/// Provide 1–4096 aligned readable IDs, readable UTF-8 name bytes and a nonoverlapping writable
/// sequence. Input buffers are copied before return; follow session ownership.
#[no_mangle]
pub unsafe extern "C" fn paint_session_group_layers(
    core: *mut PaintCore,
    session: *mut PaintSession,
    ids: *const u64,
    count: u32,
    name: *const u8,
    name_length: u64,
    out_sequence: *mut u64,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::write(out_sequence, 0)?;
        runtime::outside_callback()?;
        let ids = pointers::layer_ids(ids, count)?;
        let name = pointers::utf8(name, name_length)?;
        let sequence = runtime::registry()?
            .session(core, session)?
            .submit(Operation::GroupBatch(ids, name))?;
        pointers::write(out_sequence, sequence)
    })
}

/// ABI 1.13: atomic batch reorder/reparent. The input IDs are copied immediately.
/// # Safety
/// Provide 1–4096 aligned readable IDs and a nonoverlapping writable sequence. Follow session ownership.
#[no_mangle]
pub unsafe extern "C" fn paint_session_drop_layers(
    core: *mut PaintCore,
    session: *mut PaintSession,
    ids: *const u64,
    count: u32,
    target: u64,
    placement: u32,
    out_sequence: *mut u64,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::write(out_sequence, 0)?;
        runtime::outside_callback()?;
        if placement > 2 || (target == 0 && placement != 0) {
            return Err(ApiError::invalid("invalid layer drop placement"));
        }
        let ids = pointers::layer_ids(ids, count)?;
        let sequence = runtime::registry()?
            .session(core, session)?
            .submit(Operation::DropBatch(ids, target, placement))?;
        pointers::write(out_sequence, sequence)
    })
}
/// ABI 1.13: atomic batch deletion, with optional group-only removal.
/// # Safety
/// Provide 1–4096 aligned readable IDs and a nonoverlapping writable sequence. Follow session ownership.
#[no_mangle]
pub unsafe extern "C" fn paint_session_remove_layers(
    core: *mut PaintCore,
    session: *mut PaintSession,
    ids: *const u64,
    count: u32,
    mode: u32,
    out_sequence: *mut u64,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::write(out_sequence, 0)?;
        runtime::outside_callback()?;
        if mode > PAINT_REMOVE_KEEP_GROUP_CHILDREN {
            return Err(ApiError::invalid("invalid layer removal mode"));
        }
        let ids = pointers::layer_ids(ids, count)?;
        let sequence =
            runtime::registry()?
                .session(core, session)?
                .submit(Operation::RemoveBatch(
                    ids,
                    mode == PAINT_REMOVE_KEEP_GROUP_CHILDREN,
                ))?;
        pointers::write(out_sequence, sequence)
    })
}

/// ABI 1.68: exact-publication mask link query (non-mask layers return 1).
/// # Safety
/// Handles follow session ownership; out must be writable and nonoverlapping.
#[no_mangle]
pub unsafe extern "C" fn paint_session_layer_mask_linked(
    core: *mut PaintCore,
    session: *mut PaintSession,
    publication: u64,
    layer_id: u64,
    out: *mut u32,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::write(out, 0)?;
        let state = runtime::registry()?.session(core, session)?.publication();
        if state.info.publication != publication {
            return Err(ApiError::new(PAINT_BUSY, "publication changed"));
        }
        let layer = state
            .layers
            .iter()
            .find(|l| l.info.layer_id == layer_id)
            .ok_or_else(|| ApiError::new(PAINT_NOT_FOUND, "layer not found"))?;
        pointers::write(out, u32::from(layer.mask_linked))
    })
}

/// Read the flags and eight packed blend ranges for an exact publication.
/// # Safety
/// out must point to nine writable u32 words. Session lifetime rules apply.
#[no_mangle]
pub unsafe extern "C" fn paint_session_blend_ranges(core:*mut PaintCore,session:*mut PaintSession,publication:u64,layer_id:u64,out:*mut u32)->PaintStatus {
    boundary(|| unsafe {
        let state=runtime::registry()?.session(core,session)?.publication();
        if state.info.publication!=publication{return Err(ApiError::new(PAINT_BUSY,"publication changed"));}
        let layer=state.layers.iter().find(|l| l.info.layer_id==layer_id).ok_or_else(||ApiError::new(PAINT_NOT_FOUND,"layer not found"))?;
        pointers::write_slice(out,&layer.appearance.advanced)
    })
}
/// Null viewport commits one atomic edit. A viewport requests a transient preview.
/// # Safety
/// ranges must point to nine readable u32 words, out to a writable sequence.
/// Non-null viewport must be initialized. Session lifetime rules apply.
#[no_mangle]
pub unsafe extern "C" fn paint_session_blending(core:*mut PaintCore,session:*mut PaintSession,layer_id:u64,mode:u32,opacity:f32,fill:f32,ranges:*const u32,viewport:*const PaintViewport,out:*mut u64)->PaintStatus {
    boundary(|| unsafe {
        pointers::write(out,0)?;
        runtime::outside_callback()?;
        let advanced=pointers::read(ranges.cast::<[u32;9]>())?;
        let blend=BlendMode::from_id(mode)?;
        LayerAppearance{advanced,fill,blend,..Default::default()}.validate()?;
        if !(0.0..=1.0).contains(&opacity){return Err(ApiError::invalid("invalid opacity"));}
        let actor=runtime::registry()?.session(core,session)?;
        let seq=if viewport.is_null(){
            actor.submit(Operation::Blending(layer_id,blend,opacity,fill,advanced))?
        }else{
            actor.blending_preview(pointers::read_sized(viewport)?,layer_id,blend,(opacity,fill,advanced))?
        };
        pointers::write(out,seq)
    })
}
