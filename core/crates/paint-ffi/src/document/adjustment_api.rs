use crate::{
    api::*,
    error::{boundary, ApiError},
    pointers, runtime,
    session::Operation,
};
/// ABI 1.87. action: BEGIN=0, UPDATE=1, COMMIT=2, CANCEL=3. kind: curves=0,
/// levels=1, HSL=2, Gaussian=3, radial=5, box=6. Blur parameters: pixel radius, point count, normalized center X and Y. LUT rows: normalized X/Y, parent index (-1 for root), bend (root: 1 - relative strength). Only UPDATE accepts settings; all input is copied before queuing.
/// # Safety
/// Valid handles, readable sized settings on UPDATE, writable nonoverlapping sequence.
#[no_mangle]
pub unsafe extern "C" fn paint_session_adjustment(
    core: *mut PaintCore,
    session: *mut PaintSession,
    action: u32,
    kind: u32,
    settings: *const PaintAdjustment,
    out_sequence: *mut u64,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::write(out_sequence, 0)?;
        runtime::outside_callback()?;
        if action > 3 || kind > 12 || kind == 4 {
            return Err(ApiError::invalid("adjustment action/kind"));
        }
        let value = if action == 1 {
            let v = pointers::read_sized(settings)?;
            if v.kind != kind {
                return Err(ApiError::invalid("adjustment kind mismatch"));
            }
            let value = paint_core::Adjustment {
                kind,
                parameters: v.parameters,
                lut: v.lut.to_vec(),
            };
            value.validate()?;
            Some(value)
        } else {
            if !settings.is_null() {
                return Err(ApiError::invalid("unexpected adjustment settings"));
            }
            None
        };
        let sequence = runtime::registry()?
            .session(core, session)?
            .submit(Operation::Adjustment(action, kind, value))?;
        pointers::write(out_sequence, sequence)
    })
}

/// ABI 1.88. Read four 256-bin sampled source histograms (luma, R, G, B).
/// Requires an active adjustment and exact publication. At most 262144 source samples.
/// # Safety
/// Writable output for 1024 floats, valid session handles; no overlapping arguments.
#[no_mangle]
pub unsafe extern "C" fn paint_session_adjustment_histogram(
    core: *mut PaintCore,
    session: *mut PaintSession,
    publication: u64,
    bins: *mut f32,
    count: u32,
) -> PaintStatus {
    boundary(|| unsafe {
        runtime::outside_callback()?;
        if count != 1024 {
            return Err(ApiError::invalid("adjustment histogram size"));
        }
        let p = runtime::registry()?.session(core, session)?.publication();
        if p.info.publication != publication {
            return Err(ApiError::new(PAINT_BUSY, "publication changed"));
        }
        let h = p
            .adjustment_histogram
            .as_ref()
            .ok_or_else(|| ApiError::invalid("no adjustment histogram"))?;
        pointers::write_slice(bins, h)
    })
}

/// Create (id zero), edit, or preview (viewport provided) a filter layer.
/// # Safety
/// Valid handles, sized input records, UTF-8 buffers and writable sequence.
#[no_mangle]
pub unsafe extern "C" fn paint_session_filter_layer(
    core:*mut PaintCore, session:*mut PaintSession, id:u64, target:u64,
    settings:*const PaintAdjustment, json:*const u8, len:u64, name:*const u8, name_len:u64,
    viewport:*const PaintViewport, out:*mut u64
)->PaintStatus {
    boundary(|| unsafe {
        pointers::write(out,0)?;
        runtime::outside_callback()?;
        let v=pointers::read_sized(settings)?;
        if !matches!(v.kind,0|1|2|11|12) {return Err(ApiError::invalid("filter kind"));}
        let value=paint_core::Adjustment{kind:v.kind,parameters:v.parameters,lut:v.lut.to_vec()};
        value.validate()?;
        let actor=runtime::registry()?.session(core,session)?;
        let seq=if viewport.is_null(){
            actor.submit(Operation::FilterLayer(id,target,value,pointers::brush_json(json,len)?,pointers::utf8(name,name_len)?))?
        }else{
            actor.filter_preview(pointers::read_sized(viewport)?,id,value)?
        };
        pointers::write(out,seq)
    })
}

/// Read immutable filter controls from the published layer.
/// # Safety
/// Valid handles, writable byte buffer and length.
#[no_mangle]
pub unsafe extern "C" fn paint_session_filter_controls(
    core:*mut PaintCore, session:*mut PaintSession, publication:u64, id:u64,
    buffer:*mut u8,capacity:u64,required:*mut u64,
)->PaintStatus {
    boundary(|| unsafe {
        pointers::write(required,0)?;
        let snapshot=runtime::registry()?.session(core,session)?.publication();
        if snapshot.info.publication!=publication {return Err(ApiError::new(PAINT_BUSY,"publication changed"));}
        let layer=snapshot.layers.iter().find(|l|l.info.layer_id==id).ok_or_else(||ApiError::invalid("layer"))?;
        if let Some(json)=&layer.filter {pointers::copy_buffer(json.as_bytes(),buffer,capacity,required)?;}
        Ok(())
    })
}
