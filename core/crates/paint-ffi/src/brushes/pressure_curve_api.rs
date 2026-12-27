use crate::{
    api::*,
    error::{boundary, ApiError},
    pointers,
};
/// Pure bounded query; may run on the UI thread. JSON is 2–17 [x,y] pairs.
/// model: 0 legacy linear, 1 smooth-pchip-v1, 2 {curve, nodeModes} object.
/// Returns 257 evenly spaced samples; model 2 requires CURVE_NODE_MODES.
/// # Safety
/// Input readable for length bytes; output aligned writable for 257 f32 values.
/// Buffers must not overlap. No caller memory retained. Errors clear valid output.
#[no_mangle]
pub unsafe extern "C" fn paint_pressure_curve_samples(
    json: *const u8,
    length: u64,
    model: u32,
    out: *mut f32,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::write_slice(out, &[0.; 257])?;
        if length == 0 || length > 4096 || model > 2 {
            return Err(ApiError::invalid("pressure curve parameters"));
        }
        let text = pointers::utf8(json, length)?;
        let samples = if model == 2 {
            paint_io::brush_pressure::curve_node_samples(text.as_bytes())
        } else {
            paint_io::brush_pressure::curve_samples(text.as_bytes(), model == 1)
        }
        .map_err(|e| ApiError::new(PAINT_INVALID_ARGUMENT, e.to_string()))?;
        pointers::write_slice(out, &samples)
    })
}



#[cfg(test)]
include!("tests/pressure_curve_api_standalone.rs");
