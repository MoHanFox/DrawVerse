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

// Only the last reduced view is retained per display worker. Content IDs
// identify immutable tile versions process-wide. No layer pixels are pinned.
#[derive(Default)]
struct InkCache {
    shape: (u32, u32, u32, bool),
    bytes: Vec<u8>,
    keys: std::collections::HashMap<(u32,u32),Vec<(u64,u32)>>,
}
thread_local! {
    static INK_CACHE: std::cell::RefCell<InkCache> = Default::default();
}

/// Average after linear composition, including coincident transparent strokes.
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
        if !matches!(block,4|8|16|32|64) || !plan.operations.is_empty() {
            return Err(skip());
        }
        let width = w.div_ceil(block);
        let height = h.div_ceil(block);
        if len>16*1024*1024 || len!=u64::from(width)*u64::from(height)*4 {return Err(skip());}
        let mut white=false;
        let mut stacks=std::collections::HashMap::<(u32,u32),Vec<(usize,f32)>>::new();
        for (index,node) in plan.nodes.iter().filter(|n|n.visible).enumerate() {
            if node.kind!=NodeKind::Raster || node.mask.is_some() || node.clipped ||
                node.filter.is_some() || node.blend!=paint_core::BlendMode::Normal ||
                node.offset!=(0,0) || node.advanced!=[0;9] {return Err(skip());}
            let opacity=node.opacity*node.fill;
            if node.white_extent!=(0,0) {
                if index!=0 || node.white_extent!=(w,h) || opacity!=1. {return Err(skip());}
                white=true;
            }
            for i in node.first_tile..node.first_tile+node.tile_count {
                let coord=plan.tiles[i].coord;
                if coord.x>=w.div_ceil(64) || coord.y>=h.div_ceil(64) {continue;}
                let stack=stacks.entry((coord.x,coord.y)).or_default();
                // An explicit tile on the white layer replaces its implicit white,
                // including any erased areas. Other tiles see white underneath.
                if stack.is_empty() && white && index!=0 { stack.push((usize::MAX,1.)); }
                stack.push((i,opacity));
            }
        }
        static LUT: std::sync::OnceLock<Vec<f32>>=std::sync::OnceLock::new();
        let lut=LUT.get_or_init(|| (0..=4096).map(|i|{
            let x=i as f32/4096.;
            255.*if x<=0.0031308 {12.92*x} else {1.055*x.powf(1./2.4)-0.055}
        }).collect());
        INK_CACHE.with(|cache| {
            use paint_core::Pixel;
            let mut cache=cache.borrow_mut();
            let cache=&mut *cache;
            let shape=(w,h,block,white);
            if cache.shape!=shape || cache.keys.keys().any(|c|!stacks.contains_key(c)) {
                cache.shape=shape;
                cache.bytes=vec![if white {255} else {0};len as usize];
                cache.keys.clear();
            }
            let mut dirty=Vec::new();
            for (coord,stack) in stacks {
                let ids: Vec<_>=stack.iter().map(|&(i,o)| (if i==usize::MAX {0} else {plan.tiles[i].content_id},o.to_bits())).collect();
                if cache.keys.get(&coord)!=Some(&ids) {dirty.push((coord,stack,ids));}
            }
            // Spread overlapping layers across workers. Publish only complete
            // tiles, retaining unchanged rows of the previous preview.
            let side=64/block;
            let stride=(side*side*4) as usize;
            let workers=std::thread::available_parallelism().map_or(1,usize::from).min(8);
            let band=dirty.len().div_ceil(workers).max(96);
            let mut reduced=vec![0u8;dirty.len()*stride];
            let render=|start:usize,bytes:&mut [u8]| -> Result<(),ApiError> {
                let mut scratch=Vec::<Pixel>::new();
                for (offset,pixels) in bytes.chunks_exact_mut(stride).enumerate(){
                if cancel.is_cancelled() {return Err(ApiError::new(PAINT_CANCELLED,"preview superseded"));}
                let (coord,stack,_)=&dirty[start+offset];
                let on_white=stack[0].0==usize::MAX;
                let stack=&stack[usize::from(on_white)..];
                let (x,y)=(coord.0*64,coord.1*64);
                let single=if stack.len()==1 {plan.tiles[stack[0].0].ink_plane()} else {None};
                if single.is_none() {
                    scratch.clear();
                    scratch.resize(4096,if on_white {Pixel::WHITE} else {Pixel::TRANSPARENT});
                    for &(index,opacity) in stack {
                        let tile=&plan.tiles[index];
                        if let Some((ink,values,opaque))=tile.ink_plane(){
                            for (dst,&a) in scratch.iter_mut().zip(values.iter()) {
                                let src=ink.scaled(a);
                                let src=if opaque {src.over(Pixel::WHITE)} else {src};
                                *dst=src.scaled(opacity).over(*dst);
                            }
                        }else{
                            let pixels=tile.pin_pixels(&cancel).map_err(composition::error)?;
                            for (dst,&src) in scratch.iter_mut().zip(pixels.iter()){
                                *dst=src.scaled(opacity).over(*dst);
                            }
                        }
                    }
                }
                for dy in (0..64.min(h-y)).step_by(block as usize) {
                    for dx in (0..64.min(w-x)).step_by(block as usize) {
                        let nx=block.min(w-x-dx);
                        let ny=block.min(h-y-dy);
                        let weight=1./(nx*ny) as f32;
                        let rgba=if let Some((ink,values,opaque))=&single {
                            let mut sum=0.;
                            for row in dy..dy+ny {
                                let i=(row*64+dx) as usize;
                                sum+=values[i..i+nx as usize].iter().sum::<f32>();
                            }
                            let src=ink.scaled(sum*weight);
                            let src=if *opaque {src.over(Pixel::WHITE)} else {src};
                            let src=src.scaled(stack[0].1);
                            (if on_white {src.over(Pixel::WHITE)} else {src}).components()
                        }else{
                            let mut sum=[0f32;4];
                            for row in dy..dy+ny {
                                let i=(row*64+dx) as usize;
                                for pixel in &scratch[i..i+nx as usize] {
                                    let v=pixel.components();
                                    for k in 0..4 {sum[k]+=v[k];}
                                }
                            }
                            sum.map(|v|v*weight)
                        };
                        let alpha=rgba[3].clamp(0.,1.);
                        let i=((dy/block*side+dx/block)*4) as usize;
                        for k in 0..3 {
                            let linear=rgba[k]/alpha.max(1e-12);
                            pixels[i+k]=(lut[((linear*4096.+0.5) as usize).min(4096)]*alpha+0.5) as u8;
                        }
                        pixels[i+3]=(alpha*255.+0.5) as u8;
                    }
                }
                }
                Ok(())
            };
            std::thread::scope(|scope| -> Result<(),ApiError> {
                let mut bands=reduced.chunks_mut(band*stride).enumerate();
                let first=bands.next();
                let mut jobs=Vec::new();
                for (i,bytes) in bands {
                    let f=&render;
                    jobs.push(std::thread::Builder::new().spawn_scoped(scope,move || f(i*band,bytes)).map_err(|_|ApiError::internal())?);
                }
                if let Some((_,bytes))=first {render(0,bytes)?;}
                for job in jobs {job.join().map_err(|_|ApiError::internal())??;}
                Ok(())
            })?;
            for ((coord,_,ids),pixels) in dirty.into_iter().zip(reduced.chunks_exact(stride)) {
                let x=coord.0*side;
                let y=coord.1*side;
                let n=(side.min(width-x)*4) as usize;
                for row in 0..side.min(height-y) {
                    let dst=(((y+row)*width+x)*4) as usize;
                    let src=(row*side*4) as usize;
                    cache.bytes[dst..dst+n].copy_from_slice(&pixels[src..src+n]);
                }
                cache.keys.insert(coord,ids);
            }
            service.publish_read(key,|| pointers::write_slice(output,&cache.bytes))
        })
    })
}

#[cfg(target_endian = "little")]
type MaterialLease = (Option<Arc<[u8]>>, Option<Arc<Vec<f32>>>);
/// cbindgen:ignore
#[cfg(target_endian = "little")]
#[repr(C)]
#[derive(Default)]
pub struct InkMaterial {
    mask: *const u8,
    paper: *const f32,
    owner: *const std::ffi::c_void,
    image: [u32; 2],
    period: [u32; 2],
    depth: f32,
}

/// # Safety
/// One outstanding material owner from dv_qt_tile_dabs, released once.
/// cbindgen:ignore
#[cfg(target_endian = "little")]
#[no_mangle]
pub unsafe extern "C" fn dv_qt_release_material(owner: *const std::ffi::c_void) {
    if !owner.is_null() {
        unsafe { drop(Box::from_raw(owner.cast_mut().cast::<MaterialLease>())) };
    }
}

/// # Safety
/// Material points to one writable InkMaterial. Release its owner via dv_qt_release_material.
/// The destination holds 64 aligned DisplayDab entries. The other outputs
/// are separate writable slots, with five f32s for pigment and white flag.
/// Release a non-null plane owner via dv_qt_release_plane and the immutable
/// base owner via dv_qt_release_tile. Sequence, base and base_owner are writable.
/// cbindgen:ignore
#[cfg(target_endian = "little")]
#[no_mangle]
pub unsafe extern "C" fn dv_qt_tile_dabs(
    core: *mut PaintCore, handle: *mut PaintSession, expected: *const PaintCompositionKey,
    index: u32, dst: *mut paint_core::DisplayDab, count: *mut u32, version: *mut u64,
    pigment: *mut f32, plane: *mut *const f32, owner: *mut *const std::ffi::c_void,
    sequence: *mut u64, base: *mut *const f32, base_owner: *mut *const std::ffi::c_void, material: *mut InkMaterial,
) -> PaintStatus {
    boundary(|| unsafe {
        runtime::outside_callback()?;
        pointers::write(count, 0)?;
        pointers::write(version, 0)?;
        pointers::write(plane, std::ptr::null())?;
        pointers::write(owner, std::ptr::null())?;
        pointers::write(material, InkMaterial::default())?;
        pointers::write(sequence, 0)?;
        pointers::write(base, std::ptr::null())?;
        pointers::write(base_owner, std::ptr::null())?;
        pointers::valid_pointer(pigment)?;
        pointers::valid_pointer(dst)?;
        let key = key(expected)?;
        let session = session(core, handle)?;
        let service = session.composition();
        let (lease, _) = service.get(key)?;
        let tile = lease.plan.tiles.get(index as usize)
            .ok_or_else(|| ApiError::invalid("tile index"))?;
        let resource = tile.display_material();
        let lease = resource.and_then(|m| {
            let mask = match &m.mask { Some(v) => Some(v.upgrade()?), None => None };
            let paper = match &m.paper { Some(v) => Some(v.upgrade()?), None => None };
            Some((m, (mask, paper)))
        });
        let dabs = if resource.is_none() || lease.is_some() { tile.display_dabs() } else { &[] };
        if dabs.len() > 64 { return Err(ApiError::internal()); }
        let complete = dabs.first().is_some_and(|d| d.parent == 0 || d.parent == u64::MAX);
        // A complete replay needs only an optional immutable pre-stroke base.
        // Never force a GPU snapshot read just to assemble a display packet.
        let replay_base = if lease.is_some() && dabs.first().is_some_and(|d|d.core_radius.is_sign_positive()) {
            tile.pending_base()
        } else { None };
        // Bounds queries can read exact alpha for textured and erased content
        // without interpreting a material as a plain Gaussian dab.
        let compact = if replay_base.is_some() || (complete && resource.is_none() && !dabs.last().is_some_and(|d| d.opacity < 0.)) {
            None
        } else { tile.ink_plane() };
        let coat = if !complete && compact.is_none() { tile.display_coat() } else { None };
        service.publish_read(key, || {
            std::ptr::copy_nonoverlapping(dabs.as_ptr(), dst, dabs.len());
            if let Some((m, pins)) = lease {
                *material = InkMaterial {
                    mask: pins.0.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
                    paper: pins.1.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
                    image: m.image, period: m.period, depth: m.depth,
                    owner: Box::into_raw(Box::new(pins)).cast(),
                };
            }
            *count = dabs.len() as u32;
            *version = tile.display_version();
            if let Some(Some(pixels)) = replay_base {
                *base = pixels.as_ptr().cast();
                *base_owner = Arc::into_raw(pixels).cast();
            } else if let Some((ink, values, white)) = compact {
                if values.len() != 4096 { return Err(ApiError::internal()); }
                std::ptr::copy_nonoverlapping(ink.components().as_ptr(), pigment, 4);
                *pigment.add(4) = if white { 1. } else { 0. };
                *plane = values.as_ptr();
                *owner = Arc::into_raw(values).cast();
            } else if let Some((key, ink, values, pixels)) = coat {
                if values.len() != 4096 || pixels.len() != 4096 { return Err(ApiError::internal()); }
                *sequence = key;
                *base = pixels.as_ptr().cast();
                *base_owner = Arc::into_raw(pixels).cast();
                let color = ink.map_or([0.; 4], |p| p.components());
                std::ptr::copy_nonoverlapping(color.as_ptr(), pigment, 4);
                *pigment.add(4) = if ink.is_some() { -1. } else { -2. };
                *plane = values.as_ptr();
                *owner = Arc::into_raw(values).cast();
            }
            Ok(())
        })
    })
}

/// # Safety
/// Only pass a live owner returned by dv_qt_tile_dabs.
/// cbindgen:ignore
#[cfg(target_endian = "little")]
#[no_mangle]
pub unsafe extern "C" fn dv_qt_release_plane(owner: *const std::ffi::c_void) {
    if !owner.is_null() {
        unsafe { drop(Arc::from_raw(owner.cast::<Vec<f32>>())) };
    }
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
