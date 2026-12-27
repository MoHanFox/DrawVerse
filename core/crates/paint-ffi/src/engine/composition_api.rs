//! Versioned immutable display-plan transport. All tile reads are worker-only.
use super::composition::{self, Charge, Request};
use crate::{
    api::*,
    error::{boundary, ApiError, ApiResult},
    pointers, runtime,
    session::Session,
};
use paint_render::composition::{
    NodeKind, MAX_METADATA_BYTES, MAX_NODES, MAX_PIN_BYTES, MAX_TILES,
};
use std::{mem::size_of, sync::Arc};

fn session(core: *mut PaintCore, handle: *mut PaintSession) -> ApiResult<Arc<Session>> {
    runtime::registry()?.session(core, handle)
}

/// Process-wide current/peak accounting. Plan charges survive cancellation
/// while a worker owns immutable data; peaks are not reset by this query.
/// # Safety
/// Initialize out_usage.struct_size and follow the nonoverlapping DTO contract.
#[no_mangle]
pub unsafe extern "C" fn paint_core_composition_usage(
    core: *mut PaintCore,
    out_usage: *mut PaintCompositionUsage,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::reset_sized(
            out_usage,
            PaintCompositionUsage {
                struct_size: size_of::<PaintCompositionUsage>() as u32,
                ..Default::default()
            },
        )?;
        runtime::registry()?.core(core)?;
        pointers::write(out_usage, composition::usage())
    })
}
unsafe fn key(value: *const PaintCompositionKey) -> ApiResult<PaintCompositionKey> {
    let mut key = unsafe { pointers::read_sized(value)? };
    key.struct_size = size_of::<PaintCompositionKey>() as u32;
    Ok(key)
}

/// ABI1.81: query display-plan protocol independently of numeric GPU support.
/// Version 1 transports linear premultiplied little-endian RGBA32F tiles only.
/// # Safety
/// Initialize out_caps.struct_size; follow aligned nonoverlapping DTO contracts.
#[no_mangle]
pub unsafe extern "C" fn paint_core_composition_capabilities(
    core: *mut PaintCore,
    version: u32,
    out_caps: *mut PaintCompositionCapabilities,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::reset_sized(
            out_caps,
            PaintCompositionCapabilities {
                struct_size: size_of::<PaintCompositionCapabilities>() as u32,
                ..Default::default()
            },
        )?;
        runtime::registry()?.core(core)?;
        if version != PAINT_COMPOSITION_VERSION {
            return Err(ApiError::new(PAINT_UNSUPPORTED, "composition version"));
        }
        pointers::write(
            out_caps,
            PaintCompositionCapabilities {
                struct_size: size_of::<PaintCompositionCapabilities>() as u32,
                version,
                features: paint_render::composition::FEATURES | PAINT_COMPOSITION_LATEST_SNAPSHOT,
                max_nodes: MAX_NODES as u32,
                max_tiles: MAX_TILES as u32,
                max_leases_per_session: 2,
                tile_edge: paint_core::TILE_SIZE,
                max_pinned_bytes: MAX_PIN_BYTES as u64,
                max_metadata_bytes: MAX_METADATA_BYTES as u64,
                max_read_bytes: paint_core::TILE_BYTES as u64,
                process_plan_bytes: composition::PROCESS_PLAN_BYTES as u64,
                process_read_bytes: composition::PROCESS_READ_BYTES as u64,
                reserved: [0; 2],
            },
        )
    })
}

/// Copy into the actor's separate bounded display mailbox, outside the input
/// command FIFO. OK means accepted, not ready.
/// Request IDs and device epochs are monotonic per view, independent of revision.
/// Up to two ready/pending leases are retained; superseded pending work coalesces.
/// Unsupported content is reported as a FAILED lease without changing document,
/// history or last document error. Poll info, then release even failed leases.
/// # Safety
/// Initialize outer/nested sizes. No caller memory survives this call.
#[no_mangle]
pub unsafe extern "C" fn paint_session_request_composition(
    core: *mut PaintCore,
    handle: *mut PaintSession,
    desc: *const PaintCompositionRequest,
    out_lease: *mut u64,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::write(out_lease, 0)?;
        runtime::outside_callback()?;
        let request = Request::parse(pointers::read_sized(desc)?)?;
        let id = session(core, handle)?.request_composition(request)?;
        pointers::write(out_lease, id)
    })
}

/// Poll bounded metadata. A ready key must be passed unchanged to all reads.
/// Cancelled/released/old-generation leases return CANCELLED, never stale data.
/// # Safety
/// Initialize out_info.struct_size; lifecycle calls must be serialized.
#[no_mangle]
pub unsafe extern "C" fn paint_session_composition_info(
    core: *mut PaintCore,
    handle: *mut PaintSession,
    lease: u64,
    out_info: *mut PaintCompositionInfo,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::reset_sized(
            out_info,
            PaintCompositionInfo {
                struct_size: size_of::<PaintCompositionInfo>() as u32,
                ..Default::default()
            },
        )?;
        pointers::write(out_info, session(core, handle)?.composition().info(lease)?)
    })
}

/// Read one immutable node; mask_index=UINT32_MAX means no mask. Node/tile
/// indices belong only to this exact lease; explicit transparent tiles override
/// the white_extent default. Optional capabilities define group/blend metadata.
/// # Safety
/// Initialize key/out_node sizes; outputs must not overlap inputs.
#[no_mangle]
pub unsafe extern "C" fn paint_session_composition_node(
    core: *mut PaintCore,
    handle: *mut PaintSession,
    expected: *const PaintCompositionKey,
    index: u32,
    out_node: *mut PaintCompositionNode,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::reset_sized(
            out_node,
            PaintCompositionNode {
                struct_size: size_of::<PaintCompositionNode>() as u32,
                ..Default::default()
            },
        )?;
        let key = key(expected)?;
        let session = session(core, handle)?;
        let service = session.composition();
        let (lease, _) = service.get(key)?;
        let n = lease
            .plan
            .nodes
            .get(index as usize)
            .ok_or_else(|| ApiError::new(PAINT_NOT_FOUND, "composition node index"))?;
        let node = PaintCompositionNode {
            struct_size: size_of::<PaintCompositionNode>() as u32,
            kind: match n.kind {
                NodeKind::Raster => PAINT_COMPOSITION_RASTER,
                NodeKind::Mask => PAINT_COMPOSITION_MASK,
                NodeKind::Group => PAINT_COMPOSITION_GROUP,
            },
            layer_id: n.layer_id,
            mask_index: n.mask.map_or(u32::MAX, |i| i as u32),
            visible: u32::from(n.visible),
            opacity: n.opacity,
            fill: n.fill,
            offset_x: n.offset.0,
            offset_y: n.offset.1,
            white_width: n.white_extent.0,
            white_height: n.white_extent.1,
            first_tile: n.first_tile as u32,
            tile_count: n.tile_count as u32,
            reserved: if n.clipped {
                PAINT_COMPOSITION_NODE_CLIPPED
            } else {
                0
            } | n.blend as u64
                | if n.filter.is_some() { PAINT_COMPOSITION_NODE_FILTER } else { 0 }
                | if n.fixed_mask {
                    PAINT_COMPOSITION_NODE_FIXED_MASK
                } else {
                    0
                }
                | if lease.plan.required_features & PAINT_COMPOSITION_GROUPS != 0 {
                    n.parent.map_or(0, |i| ((i + 1) as u64) << 33)
                } else {
                    0
                },
        };
        service.publish_read(key, || pointers::write(out_node, node))
    })
}

/// Read the filter of a leased composition node.
/// # Safety
/// The key must be valid and the output must point to a sized PaintAdjustment.
#[no_mangle]
pub unsafe extern "C" fn paint_session_composition_filter(
    core: *mut PaintCore,
    handle: *mut PaintSession,
    expected: *const PaintCompositionKey,
    index: u32,
    out: *mut PaintAdjustment,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::sized_pointer(out)?;
        let key = key(expected)?;
        let session = session(core, handle)?;
        let service = session.composition();
        let (lease, _) = service.get(key)?;
        let filter = lease.plan.nodes.get(index as usize).and_then(|n| n.filter.as_ref())
            .ok_or_else(|| ApiError::new(PAINT_NOT_FOUND, "composition filter"))?;
        if filter.lut.len() > 4097 {return Err(ApiError::invalid("filter LUT size"));}
        service.publish_read(key, || {
            (*out).kind = filter.kind;
            (*out).parameters = filter.parameters;
            std::ptr::write_bytes(std::ptr::addr_of_mut!((*out).lut), 0, 1);
            pointers::write_slice(std::ptr::addr_of_mut!((*out).lut).cast::<[f32;4]>(), &filter.lut)
        })
    })
}

/// Write nine packed advanced blending words for one leased node.
#[no_mangle]
pub unsafe extern "C" fn paint_session_composition_ranges(
    core: *mut PaintCore,
    handle: *mut PaintSession,
    expected: *const PaintCompositionKey,
    index: u32,
    out: *mut u32,
) -> PaintStatus {
    boundary(|| unsafe {
        let key = key(expected)?;
        let session = session(core, handle)?;
        let service = session.composition();
        let (lease, _) = service.get(key)?;
        let n = lease
            .plan
            .nodes
            .get(index as usize)
            .ok_or_else(|| ApiError::new(PAINT_NOT_FOUND, "composition node index"))?;
        service.publish_read(key, || pointers::write_slice(out, &n.advanced))
    })
}

/// ABI1.85: read one immutable ordered group operation with the exact lease key.
/// GROUPS/DISSOLVE/CLIPPING plans contain operations. No IO or native handles.
/// # Safety
/// Initialize key/out_operation sizes; outputs must not overlap inputs.
#[no_mangle]
pub unsafe extern "C" fn paint_session_composition_operation(
    core: *mut PaintCore,
    handle: *mut PaintSession,
    expected: *const PaintCompositionKey,
    index: u32,
    out_operation: *mut PaintCompositionOperation,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::reset_sized(
            out_operation,
            PaintCompositionOperation {
                struct_size: size_of::<PaintCompositionOperation>() as u32,
                ..Default::default()
            },
        )?;
        let key = key(expected)?;
        let session = session(core, handle)?;
        let service = session.composition();
        let (lease, _) = service.get(key)?;
        let op = lease
            .plan
            .operations
            .get(index as usize)
            .ok_or_else(|| ApiError::new(PAINT_NOT_FOUND, "composition operation index"))?;
        let value = PaintCompositionOperation {
            struct_size: size_of::<PaintCompositionOperation>() as u32,
            kind: op.kind as u32,
            node_index: op.node,
            output: op.output,
            source: op.source,
            backdrop: op.backdrop,
            reserved: [
                if lease.plan.required_features & PAINT_COMPOSITION_DISSOLVE != 0 {
                    lease.plan.nodes[op.node as usize].dissolve_seed
                } else {
                    0
                },
                op.coverage.map_or(0, |i| i + 1),
            ],
        };
        service.publish_read(key, || pointers::write(out_operation, value))
    })
}

/// Copy a contiguous range of immutable tile descriptors under one publication check.
/// # Safety
/// The key must be initialized and output must cover count nonoverlapping tile records.
#[no_mangle]
pub unsafe extern "C" fn paint_session_composition_tiles(
    core: *mut PaintCore,
    handle: *mut PaintSession,
    expected: *const PaintCompositionKey,
    first: u32,
    count: u32,
    stride: u32,
    output: *mut PaintCompositionTile,
) -> PaintStatus {
    boundary(|| unsafe {
        if stride as usize != size_of::<PaintCompositionTile>() || count == 0 || count > 4096 {
            return Err(ApiError::invalid("composition descriptor batch"));
        }
        let key = key(expected)?;
        let session = session(core, handle)?;
        let service = session.composition();
        let (lease, _) = service.get(key)?;
        let end = first.checked_add(count).ok_or_else(|| ApiError::invalid("tile range"))?;
        let tiles = lease.plan.tiles.get(first as usize..end as usize)
            .ok_or_else(|| ApiError::new(PAINT_NOT_FOUND, "composition tile range"))?;
        let records: Vec<_> = tiles.iter().map(|tile| PaintCompositionTile {
            struct_size: size_of::<PaintCompositionTile>() as u32,
            format: PAINT_COMPOSITION_LINEAR_RGBA32F as u32,
            content_id: tile.content_id,
            tile_x: tile.coord.signed_x(),
            tile_y: tile.coord.signed_y(),
            required_bytes: paint_core::TILE_BYTES as u64,
            reserved: 0,
        }).collect();
        service.publish_read(key, || pointers::write_slice(output, &records))
    })
}

/// Read a stable tile identity and local signed 64px coordinates, without IO.
/// # Safety
/// Initialize key/out_tile sizes; outputs must not overlap inputs.
#[no_mangle]
pub unsafe extern "C" fn paint_session_composition_tile(
    core: *mut PaintCore,
    handle: *mut PaintSession,
    expected: *const PaintCompositionKey,
    index: u32,
    out_tile: *mut PaintCompositionTile,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::reset_sized(
            out_tile,
            PaintCompositionTile {
                struct_size: size_of::<PaintCompositionTile>() as u32,
                ..Default::default()
            },
        )?;
        let key = key(expected)?;
        let session = session(core, handle)?;
        let service = session.composition();
        let (lease, _) = service.get(key)?;
        let tile = lease
            .plan
            .tiles
            .get(index as usize)
            .ok_or_else(|| ApiError::new(PAINT_NOT_FOUND, "composition tile index"))?;
        service.publish_read(key, || {
            pointers::write(
                out_tile,
                PaintCompositionTile {
                    struct_size: size_of::<PaintCompositionTile>() as u32,
                    format: PAINT_COMPOSITION_LINEAR_RGBA32F as u32,
                    content_id: tile.content_id,
                    tile_x: tile.coord.signed_x(),
                    tile_y: tile.coord.signed_y(),
                    required_bytes: paint_core::TILE_BYTES as u64,
                    reserved: 0,
                },
            )
        })
    })
}

/// Worker-only: may perform cold storage IO. Query null/zero returns required
/// bytes/BUFFER_TOO_SMALL without IO. No partial writes, no compressed format,
/// no native GPU pointer. Capacity is bytes, at most 64KiB for version 1.
/// The process staging budget remains charged through the final copy.
/// # Safety
/// Required must be writable; buffer must cover capacity, nonoverlapping with
/// key/required. Do not call from GUI/render threads or inside callbacks.
#[no_mangle]
pub unsafe extern "C" fn paint_session_read_composition_tile(
    core: *mut PaintCore,
    handle: *mut PaintSession,
    expected: *const PaintCompositionKey,
    index: u32,
    buffer: *mut u8,
    capacity: u64,
    required: *mut u64,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::write(required, 0)?;
        runtime::outside_callback()?;
        if capacity > paint_core::TILE_BYTES as u64 {
            return Err(ApiError::invalid(
                "composition tile capacity exceeds version limit",
            ));
        }
        let key = key(expected)?;
        let session = session(core, handle)?;
        let service = session.composition();
        let (lease, cancel) = service.get(key)?;
        let tile = lease
            .plan
            .tiles
            .get(index as usize)
            .ok_or_else(|| ApiError::new(PAINT_NOT_FOUND, "composition tile index"))?;
        pointers::write(required, paint_core::TILE_BYTES as u64)?;
        if capacity < paint_core::TILE_BYTES as u64 {
            return Err(ApiError::new(
                PAINT_BUFFER_TOO_SMALL,
                "composition tile buffer too small",
            ));
        }
        pointers::valid_pointer(buffer)?;
        let _staging = Charge::read()?;
        #[cfg(target_endian = "little")]
        let pixels = tile.pin_pixels(&cancel).map_err(composition::error)?;
        // SAFETY: Pixel is transparent over four initialized f32 components.
        // The immutable pin lives through publish_read and the ABI copy.
        #[cfg(target_endian = "little")]
        let bytes = std::slice::from_raw_parts(
            pixels.as_ptr().cast::<u8>(),
            std::mem::size_of_val(&pixels[..]),
        );
        #[cfg(target_endian = "big")]
        let storage = tile.read(&cancel).map_err(composition::error)?;
        #[cfg(target_endian = "big")]
        let bytes = storage.as_slice();
        service.publish_read(key, || {
            pointers::copy_buffer(bytes, buffer, capacity, required)
        })
    })
}

/// Cancel pending work or release a ready/failed lease. Nonblocking: a worker
/// already reading retains its immutable data and budget until it finishes,
/// then rejects publication. New documents/devices and session close cancel too.
/// # Safety
/// Follow session lifetime contract; no callbacks or caller pointers retained.
#[no_mangle]
pub unsafe extern "C" fn paint_session_release_composition(
    core: *mut PaintCore,
    handle: *mut PaintSession,
    lease: u64,
) -> PaintStatus {
    boundary(|| {
        runtime::outside_callback()?;
        session(core, handle)?.composition().release(lease)
    })
}

/// Reduced display for one normal layer. Average coverage in linear light
/// before applying the transfer function. No document pixels are modified.
/// # Safety
/// The caller provides a valid lease key and writable RGBA buffer of len bytes.
/// cbindgen:ignore
#[no_mangle]
pub unsafe extern "C" fn dv_qt_ink_preview(
    core: *mut PaintCore, handle: *mut PaintSession, expected: *const PaintCompositionKey,
    block: u32, output: *mut u8, len: u64,
) -> PaintStatus {
    boundary(|| unsafe {
        runtime::outside_callback()?;
        let key = key(expected)?;
        let session = session(core, handle)?;
        let service = session.composition();
        let (lease, cancel) = service.get(key)?;
        let plan = &lease.plan;
        let (w,h) = plan.dimensions;
        let skip = || ApiError::new(PAINT_UNSUPPORTED, "full composition required");
        if !matches!(block,4|8|16|32|64) || plan.nodes.len()!=1 || !plan.operations.is_empty() {
            return Err(skip());
        }
        let width = w.div_ceil(block);
        let height = h.div_ceil(block);
        let white = plan.nodes[0].white_extent;
        if len>16*1024*1024 || len!=u64::from(width)*u64::from(height)*4
            || (white!=(0,0) && white!=(w,h)) { return Err(skip()); }
        let mut bytes=vec![if white==(0,0) {0u8} else {255};len as usize];
        static LUT: std::sync::OnceLock<Vec<f32>>=std::sync::OnceLock::new();
        let lut=LUT.get_or_init(|| (0..=4096).map(|i|{
            let x=i as f32/4096.;
            255.*if x<=0.0031308 {12.92*x} else {1.055*x.powf(1./2.4)-0.055}
        }).collect());
        for tile in &plan.tiles {
            if cancel.is_cancelled() {return Err(ApiError::new(PAINT_CANCELLED,"preview superseded"));}
            let (ink, values, opaque)=tile.ink_plane().ok_or_else(skip)?;
            let (x,y)=(tile.coord.signed_x(),tile.coord.signed_y());
            if x<0 || y<0 {return Err(skip());}
            let (x,y)=(x as u32*64,y as u32*64);
            let color=ink.components();
            for dy in (0..64.min(h.saturating_sub(y))).step_by(block as usize) {
                for dx in (0..64.min(w.saturating_sub(x))).step_by(block as usize) {
                    let nx=block.min(w-x-dx);
                    let ny=block.min(h-y-dy);
                    let mut sum=0.;
                    for row in dy..dy+ny {
                        let i=(row*64+dx) as usize;
                        sum+=values[i..i+nx as usize].iter().sum::<f32>();
                    }
                    let a=(sum/(nx*ny) as f32).clamp(0.,1.);
                    let alpha=if opaque {1.} else {a*color[3]};
                    let base=if opaque {1.-a*color[3]} else {0.};
                    let i=(((y+dy)/block*width+(x+dx)/block)*4) as usize;
                    for k in 0..3 {
                        let linear=(base+a*color[k])/alpha.max(1e-12);
                        bytes[i+k]=(lut[((linear*4096.+0.5) as usize).min(4096)]*alpha+0.5) as u8;
                    }
                    bytes[i+3]=(alpha*255.+0.5) as u8;
                }
            }
        }
        service.publish_read(key,|| pointers::write_slice(output,&bytes))
    })
}

// Private in-process Qt transport. The public copying ABI is unchanged.
// The renderer charges each retained pin against its source-byte budget.
/// # Safety
/// The key and both output slots must be valid and nonoverlapping.
/// Release the returned owner once, after the last upload using its bytes.
/// cbindgen:ignore
#[cfg(target_endian = "little")]
#[no_mangle]
pub unsafe extern "C" fn dv_qt_pin_tile(
    core: *mut PaintCore,
    handle: *mut PaintSession,
    expected: *const PaintCompositionKey,
    index: u32,
    data: *mut *const u8,
    owner: *mut *const std::ffi::c_void,
) -> PaintStatus {
    boundary(|| unsafe {
        pointers::write(data, std::ptr::null())?;
        pointers::write(owner, std::ptr::null())?;
        runtime::outside_callback()?;
        let key = key(expected)?;
        let session = session(core, handle)?;
        let service = session.composition();
        let (lease, cancel) = service.get(key)?;
        let tile = lease.plan.tiles.get(index as usize)
            .ok_or_else(|| ApiError::invalid("tile index"))?;
        let pixels = tile.pin_pixels(&cancel).map_err(composition::error)?;
        if std::mem::size_of_val(&pixels[..]) != paint_core::TILE_BYTES {
            return Err(ApiError::internal());
        }
        service.publish_read(key, || {
            // Pixel is transparent over [f32;4]. The Arc prevents in-place edits.
            *data = pixels.as_ptr().cast();
            *owner = Arc::into_raw(pixels).cast();
            Ok(())
        })
    })
}

/// # Safety
/// The pointer must be an outstanding owner returned by dv_qt_pin_tile.
/// cbindgen:ignore
#[cfg(target_endian = "little")]
#[no_mangle]
pub unsafe extern "C" fn dv_qt_release_tile(owner: *const std::ffi::c_void) {
    if !owner.is_null() {
        unsafe { drop(Arc::from_raw(owner.cast::<Box<[paint_core::Pixel]>>())) };
    }
}

/// Recompile only the display operations for an immutable preview packet.
/// # Safety
/// Provide count nodes, count pairs (advanced flags, dissolve seed), capacity
/// writable operations and three writable u32s for count, surfaces and output.
#[no_mangle]
pub unsafe extern "C" fn paint_composition_preview_ops(
    input: *const PaintCompositionNode, flags: *const u32, count: u32,
    output: *mut PaintCompositionOperation, capacity: u32, info: *mut u32,
) -> PaintStatus {
    use paint_render::composition::{Node, closures};
    boundary(|| unsafe {
        let invalid = || ApiError::new(PAINT_UNSUPPORTED, "invalid preview topology");
        if count == 0 || count as usize > MAX_NODES { return Err(invalid()); }
        pointers::valid_pointer(input)?;
        pointers::valid_pointer(flags)?;
        let mut nodes = Vec::with_capacity(count as usize);
        for i in 0..count as usize {
            let n = pointers::read_sized(input.add(i))?;
            let parent = (((n.reserved >> 33) & 65535) as usize).checked_sub(1);
            if parent.is_some_and(|j| j >= count as usize) { return Err(invalid()); }
            let mut advanced = [0; 9];
            advanced[0] = pointers::read(flags.add(2*i))?;
            nodes.push(Node {
                // A marker keeps filter-only rasters in the compiled preview.
                filter: (n.reserved & PAINT_COMPOSITION_NODE_FILTER != 0).then(|| paint_core::Adjustment {
                    kind:0, parameters:[0.;4], lut:Vec::new(),
                }),
                parent, advanced, clipped: n.reserved & PAINT_COMPOSITION_NODE_CLIPPED != 0,
                dissolve_seed: pointers::read(flags.add(2*i+1))?,
                blend: paint_core::BlendMode::from_id(n.reserved as u32).map_err(|_| invalid())?,
                kind: match n.kind {0=>NodeKind::Raster,1=>NodeKind::Mask,2=>NodeKind::Group,_=>return Err(invalid())},
                layer_id:n.layer_id, visible:n.visible!=0, opacity:n.opacity, fill:n.fill,
                mask:(n.mask_index<count).then_some(n.mask_index as usize), fixed_mask:false,
                offset:(n.offset_x,n.offset_y),white_extent:(n.white_width,n.white_height),
                first_tile:0,tile_count:n.tile_count as usize,
            });
        }
        for n in &nodes {
            let mut parent = n.parent;
            for _ in 0..16 {
                let Some(j) = parent else {break};
                parent = nodes[j].parent;
            }
            if parent.is_some() {return Err(invalid());}
        }
        let (ops, surfaces, last) = closures::compile(&nodes).map_err(|_|invalid())?;
        if ops.len() > capacity as usize {return Err(invalid());}
        let values: Vec<_> = ops.iter().map(|op| PaintCompositionOperation {
            struct_size:size_of::<PaintCompositionOperation>() as u32,
            kind:op.kind as u32,node_index:op.node,output:op.output,source:op.source,backdrop:op.backdrop,
            reserved:[nodes[op.node as usize].dissolve_seed,op.coverage.map_or(0,|i|i+1)],
        }).collect();
        pointers::write_slice(output,&values)?;
        pointers::write_slice(info,&[values.len() as u32,surfaces,last])
    })
}
