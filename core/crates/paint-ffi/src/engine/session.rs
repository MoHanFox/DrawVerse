//! Serial document ownership and immutable publication. Wake registrations are explicitly revoked.
use super::move_trace::{self, Context as TraceContext};

#[path = "session_input_paging.rs"]
mod input_paging;
use crate::{
    api::*,
    error::{ApiError, ApiResult},
};
use paint_core::{Document, InputPoint, LayerProperties};
use paint_render::{
    CachedCpuRenderer, FramePixels, PixelFormat, Region, RenderError, RenderFrame, RenderRequest,
    Renderer,
};
use paint_task::{
    Priority, SendError, SerialProgress, SerialSender, SerialWorker, TaskError, TaskPool,
    TaskTicket, WorkerState,
};
use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

#[derive(Clone)]
pub(crate) enum Operation {
    Compute(String),
    Adjustment(u32, u32, Option<paint_core::Adjustment>),
    File(crate::file_job::Request),
    #[cfg(test)]
    PanicForTest,
    New(u32, u32),
    NewWhite(u32, u32),
    NewCanvas(u32, u32, u32, bool),
    Mask(u64),
    Clipping(u64, bool),
    MaskLink(u64, bool),
    Selection(crate::selection_api::Edit),
    SelectionPixels(u32, f64, [f32; 4]),
    Bucket(paint_core::BucketFill),
    Wand(paint_core::WandSelection),
    Drop(u64, u64, u32),
    DropBatch(Vec<u64>, u64, u32),
    RemoveBatch(Vec<u64>, bool),
    Transform(u32, Option<paint_core::TransformGeometry>),
    ResizeCanvas(i32, i32, u32, u32, u32, bool, paint_core::Pixel),
    TransformLayers(Vec<u64>, bool),
    Liquify(u32, Option<paint_core::LiquifyDab>),
    LayerMove(u32, u64, i32, i32),
    LayerMoves(Vec<u64>, bool),
    PrepareLayerMove {
        ids: Vec<u64>,
        request_id: u64,
        display_scale: f64,
    },
    ClearLayerMovePreparation,
    CopyLayers(Vec<u64>),
    CutLayers(Vec<u64>, bool),
    CopySelectedPixels(Vec<u64>),
    ClearSelectedPixels(Vec<u64>),
    TextLayer(Vec<u8>, u64),
    PasteLayers(Vec<u8>, u64),
    DuplicateLayers(Vec<u64>),
    MergeLayers(Vec<u64>),
    Begin(Box<paint_core::BrushDefinition>, InputPoint, u64),
    BindWetTool(Arc<paint_core::WetTool>),
    BeginPrepared(
        Arc<crate::brush_preparation::CatalogTicket>,
        String,
        PaintBrushToolDesc,
        paint_core::Pixel,
        paint_core::BlendMode,
        InputPoint,
    ),
    Move(InputPoint),
    AirbrushTick(InputPoint),
    End,
    Cancel(bool),
    Undo,
    Redo,
    Add(String),
    Remove(u64),
    Select(u64),
    PickLayer(u32, u32, i32, i32),
    Properties(u64, LayerProperties),
    Appearance(u64, paint_core::LayerAppearance),
    FilterLayer(u64,u64,paint_core::Adjustment,String,String),
    Blending(u64,paint_core::BlendMode,f32,f32,[u32;9]),
    Translate(u64, i32, i32),
    Group(u64, String),
    RenameLayer(u64, String),
    GroupBatch(Vec<u64>, String),
    Ungroup(u64),
    Reparent(u64, u64),
    HistoryLimit(usize),
    HistorySelect {
        generation: u64,
        revision: u64,
        scope: u32,
        depth: usize,
    },
}
#[derive(Clone)]
struct Command {
    sequence: u64,
    operation: Operation,
}
pub(crate) struct LayerState {
    pub filter: Option<Arc<str>>,
    pub text: Option<Arc<str>>,
    pub text_placement:Option<[f64;3]>,
    pub image: bool,
    pub mask_linked: bool,
    pub info: PaintLayerInfo,
    pub name: String,
    pub appearance: paint_core::LayerAppearance,
    pub hierarchy: PaintLayerHierarchy,
    pub clipping: PaintLayerClipping,
}
impl LayerState {
    // Tile allocation changes during painting, but is not a layer panel property.
    fn same_panel(&self, other: &Self) -> bool {
        self.info.layer_id == other.info.layer_id
            && self.info.visible == other.info.visible
            && self.info.opacity == other.info.opacity
            && self.appearance == other.appearance
            && self.name == other.name
            && self.text == other.text
            && self.text_placement == other.text_placement
            && self.filter == other.filter
            && self.image == other.image
            && self.mask_linked == other.mask_linked
            && self.hierarchy.kind == other.hierarchy.kind
            && self.hierarchy.depth == other.hierarchy.depth
            && self.hierarchy.parent_id == other.hierarchy.parent_id
            && self.hierarchy.effective_locks == other.hierarchy.effective_locks
            && self.clipping.enabled == other.clipping.enabled
            && self.clipping.base_layer_id == other.clipping.base_layer_id
    }
}
pub(crate) struct Publication {
    pub panel_version: u64,
    pub selection_version: u64,
    pub dpi: u32,
    pub adjustment_histogram: Option<Arc<Vec<f32>>>,
    pub committed_strokes: Arc<VecDeque<u64>>,
    pub resident_preview: Option<Arc<paint_core::ResidentPreview>>,
    pub transform_sources: Option<[Arc<paint_core::ResidentPreviewSource>; 2]>,
    pub compute: String,
    pub transform: Option<paint_core::TransformGeometry>,
    pub history: Vec<PaintHistoryEntry>,
    pub selection: paint_core::Selection,
    pub info: PaintSessionInfo,
    pub layers: Vec<LayerState>,
    pub error: String,
}
impl Publication {
    pub(crate) fn resident_source(
        &self,
        id: u64,
    ) -> Option<Arc<paint_core::ResidentPreviewSource>> {
        self.resident_preview
            .as_ref()
            .filter(|preview| preview.source.id == id)
            .map(|preview| preview.source.clone())
            .or_else(|| {
                self.transform_sources
                    .as_ref()?
                    .iter()
                    .find(|source| source.id == id)
                    .cloned()
            })
    }
    fn has_resident_source(&self, id: u64) -> bool {
        self.resident_source(id).is_some()
    }
}
struct ViewSlot {
    preview_layer: u64,
    filter_preview: Option<(u64,paint_core::Adjustment)>,
    blend_preview: Option<(u64, paint_core::BlendMode,Option<(f32,f32,[u32;9])>)>,
    request_id: u64,
    generation: u64,
    request: Option<RenderRequest>,
    frame: Option<Arc<StampedFrame>>,
}
#[derive(Debug)]
pub(crate) struct StampedFrame {
    pub id: u64,
    pub request_id: u64,
    pub generation: u64,
    pub revision: u64,
    pub frame: Arc<RenderFrame>,
}
struct TaskProgressState {
    sequence: u64,
    generation: u64,
    kind: u32,
    started: Instant,
    finished: Option<Instant>,
    status: PaintStatus,
    progress: Arc<paint_core::ComputationProgress>,
}
pub(crate) struct MovePreparation {
    pub request_id: u64,
    pub ids: Vec<u64>,
    pub generation: u64,
    pub revision: u64,
    pub source: Option<Arc<paint_core::ResidentPreviewSource>>,
    pub assets: Option<Arc<Vec<u8>>>,
}
struct TransformAssetPacket {
    source_id: u64,
    max_edge: u32,
    max_bytes: u64,
    bytes: Arc<Vec<u8>>,
}
type Wake = (extern "C" fn(u64), u64);
impl Shared {
    fn notify(&self) {
        // Serialize with unregister. The callback may only enqueue a wake.
        let guard = self.wake.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((wake, token)) = *guard {
            wake(token);
        }
    }
}
struct Recovery {
    generation: u64,
    active: u64,
    snapshot: paint_core::DocumentSnapshot,
}
struct Shared {
    recovery: Mutex<Recovery>,
    wake: Mutex<Option<Wake>>,
    display_sender: std::sync::OnceLock<SerialSender<Command>>,
    composition: super::composition::Service,
    task_progress: Mutex<Option<TaskProgressState>>,
    preview_selection: Mutex<Option<(u64, Arc<Vec<u8>>)>>,
    // Identity and deformed selection assets, bounded to one active session.
    preview_assets: Mutex<Vec<(u64, Arc<Vec<u8>>)>>,
    transform_preview_assets: Mutex<Vec<TransformAssetPacket>>,
    move_preparation: Mutex<Option<Arc<MovePreparation>>>,
    move_preparation_request: AtomicU64,
    publication: Mutex<Arc<Publication>>,
    clipboard: Mutex<Option<(u64, Arc<Vec<u8>>)>>,
    views: Mutex<[ViewSlot; 4]>,
    generation: AtomicU64,
    revision: AtomicU64,
    floor: AtomicU64,
}
struct Ingress {
    sequence: u64,
    aborted: bool,
}
pub(crate) struct Session {
    pub file: Arc<Mutex<crate::file_job::FileState>>,
    file_pool: Arc<TaskPool>,
    shared: Arc<Shared>,
    sender: SerialSender<Command>,
    worker: Mutex<SerialWorker<Command>>,
    pool: Arc<TaskPool>,
    ingress: Mutex<Ingress>,
}
struct RenderJob {
    trace: TraceContext,
    ticket: TaskTicket<ApiResult<RenderFrame>>,
    request_id: u64,
    generation: u64,
    revision: u64,
}
struct Engine {
    committed_strokes: Arc<VecDeque<u64>>,
    files: crate::file_job::FileService,
    document: Document,
    active_input: Option<input_paging::Active>,
    deferred: VecDeque<Command>,
    next_service: Instant,
    wet_tool: Arc<paint_core::WetTool>,
    wet_lease: Option<paint_core::WetLease>,
    shared: Arc<Shared>,
    pool: Arc<TaskPool>,
    jobs: [Option<RenderJob>; 4],
    renderers: [Arc<CachedCpuRenderer>; 4],
    generation: u64,
    publication: u64,
    completed: u64,
    error: Option<(u64, ApiError)>,
    modified: bool,
    dirty: bool,
    aborted: bool,
    floor: u64,
    frames: u64,
    // (latest document revision, oldest revision with identical rendered pixels).
    equivalent_pixels: (u64, u64),
    failed_views: [Option<(u64, u64, u64)>; 4],
}
impl Session {
    #[cfg(test)]
    pub fn new(width: u32, height: u32) -> ApiResult<Self> {
        Self::with_wet_tool(width, height, paint_core::WetTool::default())
    }
    #[cfg(test)]
    fn with_wet_tool(width: u32, height: u32, wet_tool: paint_core::WetTool) -> ApiResult<Self> {
        Self::with_storage_and_wet_tool(
            width,
            height,
            crate::storage_api::CoreStorage::system(),
            Arc::new(wet_tool),
        )
    }
    pub fn with_storage(
        width: u32,
        height: u32,
        storage: Arc<crate::storage_api::CoreStorage>,
    ) -> ApiResult<Self> {
        Self::with_storage_and_wet_tool(
            width,
            height,
            storage,
            Arc::new(paint_core::WetTool::default()),
        )
    }
    pub(crate) fn with_storage_and_wet_tool(
        width: u32,
        height: u32,
        storage: Arc<crate::storage_api::CoreStorage>,
        wet_tool: Arc<paint_core::WetTool>,
    ) -> ApiResult<Self> {
        let document =
            Document::with_storage(width, height, storage.options, storage.space.clone())?;
        let initial = publish(&document, 1, 1, 0, None, false);
        let shared = Arc::new(Shared {
            recovery: Mutex::new(Recovery {
                generation: 1,
                active: document.active_layer(),
                snapshot: document.snapshot(),
            }),
            wake: Mutex::default(),
            display_sender: Default::default(),
            composition: super::composition::Service::default(),
            task_progress: Mutex::new(None),
            preview_selection: Mutex::new(None),
            preview_assets: Mutex::new(Vec::new()),
            transform_preview_assets: Mutex::new(Vec::new()),
            move_preparation: Mutex::new(None),
            move_preparation_request: AtomicU64::new(0),
            generation: AtomicU64::new(1),
            revision: AtomicU64::new(1),
            floor: AtomicU64::new(0),
            publication: Mutex::new(Arc::new(initial)),
            clipboard: Mutex::new(None),
            views: Mutex::new(std::array::from_fn(|_| ViewSlot {
                preview_layer: 0,
                filter_preview: None,
                blend_preview: None,
                request_id: 0,
                generation: 1,
                request: None,
                frame: None,
            })),
        });
        let pool = Arc::new(TaskPool::new(2, 8).map_err(task_error)?);
        let file_pool = Arc::new(TaskPool::new(1, 1).map_err(task_error)?);
        let file = Arc::new(Mutex::new(crate::file_job::FileState::default()));
        let mut engine = Engine {
            files: crate::file_job::FileService::new(Arc::clone(&file), Arc::clone(&file_pool)),
            document,
            active_input: None,
            deferred: VecDeque::new(),
            next_service: Instant::now(),
            wet_tool,
            wet_lease: None,
            shared: Arc::clone(&shared),
            pool: Arc::clone(&pool),
            jobs: std::array::from_fn(|_| None),
            renderers: std::array::from_fn(|_| Arc::new(CachedCpuRenderer::default())),
            generation: 1,
            publication: 1,
            completed: 0,
            committed_strokes: Arc::new(VecDeque::new()),
            error: None,
            modified: false,
            dirty: true,
            aborted: false,
            floor: 0,
            frames: 0,
            equivalent_pixels: (0, 0),
            failed_views: std::array::from_fn(|_| None),
        };
        engine.default_view();
        let mut service_after_batch = false;
        let worker =
            SerialWorker::<Command>::spawn_resumable(4096, Duration::from_millis(8), move |command, token| {
                if token.is_cancelled() {
                    return SerialProgress::default();
                }
                if let Some(command) = command {
                    // Drain the FIFO before servicing a burst. Page continuations
                    // retain their existing publication and cancellation guards.
                    service_after_batch |= matches!(
                        command.operation,
                        Operation::Begin(..) | Operation::BeginPrepared(..) | Operation::Move(..) | Operation::End
                        | Operation::Undo | Operation::Redo | Operation::HistorySelect { .. }
                        | Operation::Translate(..) | Operation::PickLayer(..) | Operation::LayerMoves(..)
                        | Operation::LayerMove(..) | Operation::TransformLayers(..)
                        | Operation::Liquify(PAINT_LIQUIFY_UNDO | PAINT_LIQUIFY_REDO, _)
                    ) || matches!(command.operation, Operation::Transform(kind, _) if kind != PAINT_TRANSFORM_UPDATE);
                    let moving = matches!(command.operation, Operation::Move(..));
                    engine.receive(command);
                    // Expensive dabs can keep the FIFO nonempty for an entire
                    // stroke. Publish complete pages even during a burst.
                    if moving && engine.dirty && Instant::now() >= engine.next_service {
                        engine.tick();
                        engine.next_service = Instant::now() + Duration::from_millis(8);
                    }
                } else {
                    service_after_batch = false;
                    engine.resume_input();
                    if (engine.active_input.is_none() && engine.deferred.is_empty())
                        || Instant::now() >= engine.next_service
                    {
                        engine.tick();
                        engine.next_service = Instant::now() + Duration::from_millis(8);
                    }
                }
                SerialProgress {
                    ready: service_after_batch || engine.active_input.is_some() || !engine.deferred.is_empty(),
                    retained: engine.deferred.len() + usize::from(engine.active_input.is_some()),
                }
            })
            .map_err(|error| ApiError::new(PAINT_INTERNAL_ERROR, error.to_string()))?;
        let _ = shared.display_sender.set(worker.sender());
        Ok(Self {
            file,
            file_pool,
            shared,
            sender: worker.sender(),
            worker: Mutex::new(worker),
            pool,
            ingress: Mutex::new(Ingress {
                sequence: 0,
                aborted: false,
            }),
        })
    }
    pub fn trace_session_id(&self) -> u64 {
        Arc::as_ptr(&self.shared) as usize as u64
    }
    pub fn stop(&self) {
        self.shared.composition.close();
        self.file
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .cancel
            .cancel();
        self.worker
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .shutdown();
        self.pool.shutdown();
        self.file_pool.shutdown();
    }
    pub fn submit_file(&self, request: crate::file_job::Request) -> ApiResult<u64> {
        if request.generation != self.shared.generation.load(Ordering::Acquire) {
            return Err(ApiError::new(PAINT_BUSY, "stale file document generation"));
        }
        let id = self
            .file
            .lock()
            .map_err(|_| ApiError::internal())?
            .reserve(&request)?;
        if let Err(error) = self.submit(Operation::File(request)) {
            self.file
                .lock()
                .map_err(|_| ApiError::internal())?
                .finish(Some(error.clone()), 0, 0);
            return Err(error);
        }
        Ok(id)
    }
    pub fn submit(&self, operation: Operation) -> ApiResult<u64> {
        let mut ingress = self.ingress.lock().map_err(|_| ApiError::internal())?;
        if ingress.aborted
            && matches!(
                operation,
                Operation::Move(_) | Operation::AirbrushTick(_) | Operation::End
            )
        {
            return Err(ApiError::new(PAINT_CANCELLED, "stroke already rolled back"));
        }
        let sequence = ingress
            .sequence
            .checked_add(1)
            .ok_or_else(ApiError::internal)?;
        let command = Command {
            sequence,
            operation: operation.clone(),
        };
        let trace = TraceContext {
            session: Arc::as_ptr(&self.shared) as usize as u64,
            sequence,
            generation: self.shared.generation.load(Ordering::Acquire),
            revision: self.shared.revision.load(Ordering::Acquire),
            ..Default::default()
        };
        if let Operation::LayerMove(kind, ..) = operation {
            move_trace::point("command.submit", trace, kind as i64);
        }
        let result = if matches!(operation, Operation::Cancel(_)) {
            self.sender.send_cancel(command, |c| {
                matches!(c.operation, Operation::Move(_) | Operation::AirbrushTick(_))
            })
        } else if matches!(operation, Operation::Liquify(PAINT_LIQUIFY_STROKE_END, _)) {
            // Reserve closure without discarding any deformation samples.
            self.sender.send_cancel(command, |_| false)
        } else if matches!(operation, Operation::LayerMove(PAINT_LAYER_MOVE_UPDATE, ..)) {
            self.sender.send_cancel(command, |c| {
                matches!(
                    c.operation,
                    Operation::LayerMove(PAINT_LAYER_MOVE_UPDATE, ..)
                )
            })
        } else if matches!(
            operation,
            Operation::LayerMove(PAINT_LAYER_MOVE_COMMIT | PAINT_LAYER_MOVE_CANCEL, ..)
        ) {
            self.sender.send_cancel(command, |_| false)
        } else if matches!(operation, Operation::Transform(PAINT_TRANSFORM_UPDATE, _)) {
            // Absolute previews supersede only an adjacent preview tail, never a checkpoint.
            self.sender.send_cancel(command, |c| {
                matches!(c.operation, Operation::Transform(PAINT_TRANSFORM_UPDATE, _))
            })
        } else if matches!(
            operation,
            Operation::Transform(
                PAINT_TRANSFORM_CHECKPOINT | PAINT_TRANSFORM_CANCEL | PAINT_TRANSFORM_COMMIT,
                _
            )
        ) {
            self.sender.send_cancel(command, |_| false)
        } else {
            self.sender.try_send(command)
        };
        match result {
            Ok(()) => {
                if let Operation::LayerMove(kind, ..) = operation {
                    move_trace::point("command.queued", trace, kind as i64);
                }
                ingress.sequence = sequence;
                if matches!(
                    operation,
                    Operation::Begin(..) | Operation::BeginPrepared(..)
                ) {
                    ingress.aborted = false;
                }
                if matches!(operation, Operation::Cancel(_)) {
                    ingress.aborted = true;
                }
                Ok(sequence)
            }
            Err(SendError::Full)
                if matches!(
                    operation,
                    Operation::Move(_) | Operation::AirbrushTick(_) | Operation::End
                ) =>
            {
                self.sender
                    .send_cancel(
                        Command {
                            sequence,
                            operation: Operation::Cancel(true),
                        },
                        |c| matches!(c.operation, Operation::Move(_) | Operation::AirbrushTick(_)),
                    )
                    .map_err(send_error)?;
                ingress.sequence = sequence;
                ingress.aborted = true;
                Err(ApiError::new(
                    PAINT_LIMIT_EXCEEDED,
                    "input queue full; entire stroke cancelled",
                ))
            }
            Err(error) => Err(send_error(error)),
        }
    }
    pub fn layer_clipboard(&self, sequence: u64) -> ApiResult<Arc<Vec<u8>>> {
        let result = self
            .shared
            .clipboard
            .lock()
            .map_err(|_| ApiError::invalid("clipboard poisoned"))?;
        match result.as_ref() {
            Some((id, bytes)) if *id == sequence => Ok(bytes.clone()),
            _ => Err(ApiError::new(PAINT_NOT_FOUND, "copy result not available")),
        }
    }
    pub fn publication(&self) -> Arc<Publication> {
        Arc::clone(
            &self
                .shared
                .publication
                .lock()
                .unwrap_or_else(|e| e.into_inner()),
        )
    }
    pub fn composition(&self) -> &super::composition::Service {
        self.shared
            .composition
            .generation(self.shared.generation.load(Ordering::Acquire));
        &self.shared.composition
    }
    pub fn request_composition(&self, request: super::composition::Request) -> ApiResult<u64> {
        let published = self.publication().info;
        let request = self.composition().reserve(
            request,
            published.document_generation,
            published.revision,
        )?;
        // Display requests have their own bounded/coalescing mailbox. They
        // never occupy the real pen/history FIFO or consume command sequences.
        self.sender.request_service();
        Ok(request.key.lease_id)
    }
    pub fn prepare_layer_move(
        &self,
        ids: Vec<u64>,
        request_id: u64,
        display_scale: f64,
    ) -> ApiResult<u64> {
        self.submit(Operation::PrepareLayerMove {
            ids,
            request_id,
            display_scale,
        })
    }
    pub fn clear_layer_move_preparation(&self) -> ApiResult<u64> {
        self.submit(Operation::ClearLayerMovePreparation)
    }
    pub fn move_preparation(&self) -> Option<Arc<MovePreparation>> {
        let preparation = self
            .shared
            .move_preparation
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()?;
        (preparation.generation == self.shared.generation.load(Ordering::Acquire)
            && preparation.revision == self.shared.revision.load(Ordering::Acquire))
        .then_some(preparation)
    }
    pub fn move_preparation_assets(
        &self,
        generation: u64,
        request_id: u64,
        source_id: u64,
    ) -> ApiResult<Arc<Vec<u8>>> {
        let preparation = self
            .move_preparation()
            .ok_or_else(|| ApiError::new(PAINT_NOT_FOUND, "move preparation is stale"))?;
        if preparation.generation != generation
            || preparation.request_id != request_id
            || preparation.source.as_ref().map(|source| source.id) != Some(source_id)
        {
            return Err(ApiError::new(PAINT_BUSY, "move preparation replaced"));
        }
        preparation
            .assets
            .clone()
            .ok_or_else(|| ApiError::new(PAINT_NOT_FOUND, "move source needs the pixel fallback"))
    }
    pub fn resident_assets(
        &self,
        preview: &paint_core::ResidentPreview,
    ) -> ApiResult<Arc<Vec<u8>>> {
        if let Some(bytes) = self
            .shared
            .move_preparation
            .lock()
            .map_err(|_| ApiError::internal())?
            .as_ref()
            .filter(|preparation| {
                preparation
                    .source
                    .as_ref()
                    .is_some_and(|source| source.id == preview.source.id)
            })
            .and_then(|preparation| preparation.assets.clone())
        {
            return Ok(bytes);
        }
        self.resident_source_assets(&preview.source)
    }
    pub(crate) fn resident_source_assets(
        &self,
        source: &Arc<paint_core::ResidentPreviewSource>,
    ) -> ApiResult<Arc<Vec<u8>>> {
        let publication = self.publication();
        if let Some((_, bytes)) = self
            .shared
            .preview_assets
            .lock()
            .map_err(|_| ApiError::internal())?
            .iter()
            .find(|(id, _)| *id == source.id)
        {
            return Ok(bytes.clone());
        }
        let bytes = Arc::new(if publication.info.flags & PAINT_SESSION_LAYER_MOVE != 0 {
            let scale = self
                .shared
                .views
                .lock()
                .map_err(|_| ApiError::internal())?
                .iter()
                .take(2)
                .filter_map(|slot| slot.request)
                .map(|request| {
                    (f64::from(request.width) / request.region.width)
                        .max(f64::from(request.height) / request.region.height)
                })
                .reduce(f64::max)
                .unwrap_or(1.);
            crate::liquify_api::move_preview_assets(source, scale)?
        } else {
            crate::liquify_api::preview_assets(source)?
        });
        let current = self.publication();
        if current.info.document_generation != publication.info.document_generation
            || !current.has_resident_source(source.id)
        {
            return Err(ApiError::new(PAINT_BUSY, "liquify source replaced"));
        }
        let mut assets = self
            .shared
            .preview_assets
            .lock()
            .map_err(|_| ApiError::internal())?;
        if assets.len() == 2 {
            assets.remove(0);
        }
        assets.push((source.id, bytes.clone()));
        Ok(bytes)
    }
    #[cfg(test)]
    pub fn transform_resident_assets(
        &self,
        preview: &paint_core::ResidentPreview,
        max_edge: u32,
        max_bytes: u64,
    ) -> ApiResult<Arc<Vec<u8>>> {
        self.transform_source_assets(&preview.source, max_edge, max_bytes)
    }
    pub fn transform_source_assets(
        &self,
        source: &Arc<paint_core::ResidentPreviewSource>,
        max_edge: u32,
        max_bytes: u64,
    ) -> ApiResult<Arc<Vec<u8>>> {
        let publication = self.publication();
        if publication.info.flags & (PAINT_SESSION_TRANSFORM | PAINT_SESSION_LIQUIFY) == 0
            || !publication.has_resident_source(source.id)
        {
            return Err(ApiError::new(
                PAINT_UNSUPPORTED,
                "full resolution transform source",
            ));
        }
        if let Some(packet) = self
            .shared
            .transform_preview_assets
            .lock()
            .map_err(|_| ApiError::internal())?
            .iter()
            .find(|packet| {
                packet.source_id == source.id
                    && packet.max_edge == max_edge
                    && packet.max_bytes == max_bytes
            })
        {
            return Ok(packet.bytes.clone());
        }
        let bytes = Arc::new(crate::liquify_api::transform_preview_assets(
            source, max_edge, max_bytes,
        )?);
        let current = self.publication();
        if current.info.document_generation != publication.info.document_generation
            || !current.has_resident_source(source.id)
        {
            return Err(ApiError::new(PAINT_BUSY, "transform source replaced"));
        }
        let mut packets = self
            .shared
            .transform_preview_assets
            .lock()
            .map_err(|_| ApiError::internal())?;
        packets.retain(|packet| packet.source_id != source.id);
        if packets.len() == 2 {
            packets.remove(0);
        }
        packets.push(TransformAssetPacket {
            source_id: source.id,
            max_edge,
            max_bytes,
            bytes: bytes.clone(),
        });
        Ok(bytes)
    }
    pub fn resident_alternate_assets(&self, current_source: u64) -> ApiResult<(u64, Arc<Vec<u8>>)> {
        let publication = self.publication();
        let sources = publication
            .transform_sources
            .as_ref()
            .filter(|sources| sources.iter().any(|source| source.id == current_source))
            .ok_or_else(|| ApiError::new(PAINT_NOT_FOUND, "no alternate resident source"))?;
        let source = sources
            .iter()
            .find(|source| source.id != current_source)
            .ok_or_else(|| ApiError::new(PAINT_NOT_FOUND, "no alternate resident source"))?;
        Ok((source.id, self.resident_source_assets(source)?))
    }
    pub fn resident_selection(
        &self,
        preview: &paint_core::ResidentPreview,
    ) -> ApiResult<Arc<Vec<u8>>> {
        if let Some((id, bytes)) = self
            .shared
            .preview_selection
            .lock()
            .map_err(|_| ApiError::internal())?
            .as_ref()
        {
            if *id == preview.source.id {
                return Ok(bytes.clone());
            }
        }
        let bytes = Arc::new(crate::liquify_api::preview_selection(&preview.source)?);
        if self
            .publication()
            .resident_preview
            .as_ref()
            .is_none_or(|p| p.source.id != preview.source.id)
        {
            return Err(ApiError::new(PAINT_BUSY, "resident selection replaced"));
        }
        *self
            .shared
            .preview_selection
            .lock()
            .map_err(|_| ApiError::internal())? = Some((preview.source.id, bytes.clone()));
        Ok(bytes)
    }
    pub fn task_progress(&self) -> PaintTaskProgress {
        let task = self
            .shared
            .task_progress
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mut result = PaintTaskProgress {
            struct_size: std::mem::size_of::<PaintTaskProgress>() as u32,
            ..Default::default()
        };
        if let Some(task) = task.as_ref() {
            let progress = task.progress.snapshot();
            result.state = if task.finished.is_none() {
                PAINT_TASK_RUNNING
            } else if task.status == PAINT_OK {
                PAINT_TASK_SUCCEEDED
            } else {
                PAINT_TASK_FAILED
            };
            result.kind = task.kind;
            result.phase = progress.phase as u32;
            result.status = task.status;
            result.sequence = task.sequence;
            result.document_generation = task.generation;
            result.stage = progress.stage;
            result.completed = progress.completed;
            result.total = progress.total;
            result.elapsed_ms = task
                .finished
                .unwrap_or_else(Instant::now)
                .duration_since(task.started)
                .as_millis()
                .min(u64::MAX as u128) as u64;
            if result.state == PAINT_TASK_RUNNING && self.sender.state() == WorkerState::Panicked {
                result.state = PAINT_TASK_FAILED;
                result.status = PAINT_INTERNAL_ERROR;
            }
        }
        result
    }
    pub fn recover_to(&self, path: &std::path::Path) -> ApiResult<()> {
        if self.sender.state() != WorkerState::Panicked {
            return Err(ApiError::new(PAINT_BUSY, "session is not quarantined"));
        }
        let saved = self.shared.recovery.lock().unwrap_or_else(|e| e.into_inner());
        if saved.generation != self.publication().info.document_generation {
            return Err(ApiError::new(PAINT_BUSY, "no checkpoint for this document"));
        }
        paint_io::save_recovery(path, &saved.snapshot, saved.active)
            .map_err(crate::file_job::io_error)
    }
    pub fn set_wake(&self, wake: Option<extern "C" fn(u64)>, token: u64) {
        *self.shared.wake.lock().unwrap_or_else(|e| e.into_inner()) =
            wake.map(|callback| (callback, token));
    }
    pub fn info(&self) -> PaintSessionInfo {
        let mut info = self.publication().info;
        info.queue_length = self.sender.pending() as u32;
        let state = self.sender.state();
        if state != WorkerState::Running {
            info.flags &= !PAINT_SESSION_RUNNING;
        }
        if state == WorkerState::Panicked {
            info.flags |= PAINT_SESSION_FAILED;
            info.last_error_status = PAINT_INTERNAL_ERROR;
            info.last_error_sequence = info.completed_sequence;
        }
        info
    }
    pub fn execution_error(&self, sequence: u64) -> ApiResult<String> {
        if self.sender.state() == WorkerState::Panicked {
            if sequence != self.publication().info.completed_sequence {
                return Err(ApiError::new(PAINT_BUSY, "execution error changed"));
            }
            return Ok("document worker panicked; session quarantined".into());
        }
        let publication = self.publication();
        if publication.info.last_error_sequence != sequence {
            return Err(ApiError::new(PAINT_BUSY, "execution error changed"));
        }
        Ok(publication.error.clone())
    }
    pub fn viewport(&self, view: PaintViewport) -> ApiResult<u64> {
        self.viewport_for_layer(view, 0)
    }
    pub fn viewport_for_layer(&self, view: PaintViewport, layer: u64) -> ApiResult<u64> {
        self.viewport_options(view, layer, None, None)
    }
    pub fn blend_preview(
        &self,
        view: PaintViewport,
        layer: u64,
        blend: paint_core::BlendMode,
    ) -> ApiResult<u64> {
        if view.view_id > 1 || layer == 0 {
            return Err(ApiError::invalid(
                "blend previews require slot 0/1 and an explicit layer",
            ));
        }
        let publication = self.publication();
        if !publication
            .layers
            .iter()
            .any(|l| l.info.layer_id == layer && l.hierarchy.kind != PAINT_LAYER_MASK)
        {
            return Err(ApiError::new(
                PAINT_NOT_FOUND,
                "blend preview layer not found",
            ));
        }
        self.viewport_options(view, 0, None, Some((layer, blend,None)))
    }
    pub fn blending_preview(&self,view:PaintViewport,layer:u64,blend:paint_core::BlendMode,settings:(f32,f32,[u32;9]))->ApiResult<u64>{
        if view.view_id>1 || layer==0{return Err(ApiError::invalid("invalid preview"));}
        self.viewport_options(view,0,None,Some((layer,blend,Some(settings))))
    }
    pub fn filter_preview(&self,view:PaintViewport,id:u64,settings:paint_core::Adjustment)->ApiResult<u64>{
        if view.view_id>1 || id==0{return Err(ApiError::invalid("invalid filter preview"));}
        self.viewport_options(view,0,Some((id,settings)),None)
    }
    fn viewport_options(
        &self,
        view: PaintViewport,
        layer: u64,
        filter_preview: Option<(u64,paint_core::Adjustment)>,
    blend_preview: Option<(u64, paint_core::BlendMode,Option<(f32,f32,[u32;9])>)>,
    ) -> ApiResult<u64> {
        if layer != 0 && (view.view_id < 2 || view.pixel_width > 96 || view.pixel_height > 96) {
            return Err(ApiError::invalid(
                "previews require slot 2/3 and at most 96px per edge",
            ));
        }
        if self.sender.state() == WorkerState::Panicked {
            return Err(ApiError::internal());
        }
        if view.view_id >= 4 || view.enabled > 1 || view.reserved != 0 {
            return Err(ApiError::invalid("invalid viewport slot/flags"));
        }
        let request = RenderRequest {
            region: Region {
                x: view.x,
                y: view.y,
                width: view.width,
                height: view.height,
            },
            width: view.pixel_width,
            height: view.pixel_height,
            format: PixelFormat::SrgbRgba8Premultiplied,
        };
        if view.enabled == 1 {
            request.validate().map_err(render_error)?;
        }
        let publication = self.publication();
        if layer != 0 && !publication.layers.iter().any(|l| l.info.layer_id == layer) {
            return Err(ApiError::new(PAINT_NOT_FOUND, "preview layer not found"));
        }
        if publication.info.document_generation != view.document_generation {
            return Err(ApiError::new(PAINT_BUSY, "document generation changed"));
        }
        let mut slots = self.shared.views.lock().map_err(|_| ApiError::internal())?;
        if self.shared.generation.load(Ordering::Acquire) != view.document_generation {
            return Err(ApiError::new(PAINT_BUSY, "document generation changed"));
        }
        let slot = &mut slots[view.view_id as usize];
        slot.request_id = slot
            .request_id
            .checked_add(1)
            .ok_or_else(ApiError::internal)?;
        slot.generation = view.document_generation;
        slot.preview_layer = layer;
        slot.filter_preview = filter_preview;
        slot.blend_preview = blend_preview;
        slot.request = (view.enabled == 1).then_some(request);
        let old = slot.frame.take();
        let id = slot.request_id;
        drop(slots);
        drop(old);
        if matches!(view.view_id, 0 | 3) && view.enabled == 1 {
            self.sender.request_service();
        }
        Ok(id)
    }
    /// One pixel of a rendered frame, for the eyedropper. Read-only: no history, no dirty tiles.
    pub fn sample_pixel(&self, slot: u32, x: i64, y: i64) -> ApiResult<[f32; 4]> {
        self.frame(slot)?.sample(x, y)
    }
    pub fn frame(&self, slot: u32) -> ApiResult<Arc<StampedFrame>> {
        if self.sender.state() == WorkerState::Panicked {
            return Err(ApiError::internal());
        }
        if slot >= 4 {
            return Err(ApiError::invalid("invalid frame slot"));
        }
        let frame = self.shared.views.lock().map_err(|_| ApiError::internal())?[slot as usize]
            .frame
            .clone()
            .ok_or_else(|| ApiError::new(PAINT_BUSY, "frame pending or viewport disabled"))?;
        if frame.generation != self.shared.generation.load(Ordering::Acquire)
            || frame.revision < self.shared.floor.load(Ordering::Acquire)
        {
            return Err(ApiError::new(PAINT_BUSY, "frame predates document change"));
        }
        Ok(frame)
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        self.stop();
    }
}
fn send_error(error: SendError) -> ApiError {
    match error {
        SendError::Full => ApiError::new(PAINT_LIMIT_EXCEEDED, "input queue full"),
        SendError::Stopped => ApiError::new(PAINT_CANCELLED, "session stopped"),
        SendError::Panicked => ApiError::internal(),
    }
}
fn task_error(error: TaskError) -> ApiError {
    match error {
        TaskError::Cancelled => ApiError::new(PAINT_CANCELLED, "render cancelled"),
        TaskError::QueueFull => ApiError::new(PAINT_LIMIT_EXCEEDED, "render queue full"),
        _ => ApiError::new(PAINT_INTERNAL_ERROR, error.to_string()),
    }
}
fn render_error(error: RenderError) -> ApiError {
    match error {
        RenderError::Cancelled => ApiError::new(PAINT_CANCELLED, "render cancelled"),
        RenderError::ResourceLimit => {
            ApiError::new(PAINT_LIMIT_EXCEEDED, "render work budget exceeded")
        }
        RenderError::InvalidRequest => ApiError::invalid("invalid or oversized render request"),
        RenderError::Storage(message) => ApiError::new(PAINT_IO_ERROR, message),
    }
}
fn publish(
    doc: &Document,
    generation: u64,
    publication: u64,
    completed: u64,
    error: Option<&(u64, ApiError)>,
    modified: bool,
) -> Publication {
    let (width, height) = doc.dimensions();
    let (undo, redo) = doc
        .transform_history_depth()
        .or_else(|| doc.liquify_history_depth())
        .unwrap_or_else(|| doc.history_depth());
    let layers = doc
        .layers()
        .iter()
        .zip(doc.layer_hierarchies())
        .zip(doc.layer_clipping_bases())
        .map(|((layer, (parent, depth, locks)), base)| LayerState {
            filter: layer.adjustment_filter().map(|_|Arc::from(layer.filter_controls())),
            text: layer.text_source(),
            text_placement:layer.text_placement(),
            mask_linked: layer.mask_linked(),
            image: layer.is_image(),
            clipping: PaintLayerClipping {
                struct_size: std::mem::size_of::<PaintLayerClipping>() as u32,
                enabled: u32::from(layer.is_clipped()),
                base_layer_id: base,
            },
            info: PaintLayerInfo {
                struct_size: std::mem::size_of::<PaintLayerInfo>() as u32,
                visible: u32::from(layer.properties().visible),
                layer_id: layer.id(),
                opacity: layer.properties().opacity,
                name_length: layer.name().len() as u64,
                allocated_tiles: layer.tile_count() as u64,
                ..Default::default()
            },
            name: layer.name().into(),
            appearance: layer.appearance(),
            hierarchy: {
                PaintLayerHierarchy {
                    struct_size: std::mem::size_of::<PaintLayerHierarchy>() as u32,
                    kind: if layer.is_mask() {
                        PAINT_LAYER_MASK
                    } else {
                        u32::from(layer.is_group())
                    },
                    parent_id: parent,
                    depth,
                    effective_locks: locks,
                }
            },
        })
        .collect();
    Publication {
        panel_version: publication,
        selection_version: publication,
        dpi: doc.dpi(),
        adjustment_histogram: doc.adjustment_histogram(),
        committed_strokes: Arc::new(VecDeque::new()),
        resident_preview: doc.resident_preview().map(Arc::new),
        transform_sources: doc.transform_preview_sources(),
        compute: doc.compute_backend_name(),
        transform: doc.transform_geometry(),
        selection: doc.selection().clone(),
        info: PaintSessionInfo {
            struct_size: std::mem::size_of::<PaintSessionInfo>() as u32,
            flags: (if doc.adjustment_active() {
                PAINT_SESSION_ADJUSTMENT
            } else {
                0
            }) | PAINT_SESSION_RUNNING
                | if doc.layer_move_active() {
                    PAINT_SESSION_LAYER_MOVE
                } else {
                    0
                }
                | if doc.transform_active() {
                    PAINT_SESSION_TRANSFORM
                } else {
                    0
                }
                | if modified { PAINT_SESSION_MODIFIED } else { 0 }
                | if doc.liquify_active() {
                    PAINT_SESSION_LIQUIFY
                } else {
                    0
                },
            document_generation: generation,
            publication,
            completed_sequence: completed,
            revision: doc.revision(),
            active_layer_id: doc.active_layer(),
            last_error_sequence: error.map_or(0, |e| e.0),
            width,
            height,
            layer_count: doc.layers().len() as u32,
            undo_depth: undo as u32,
            redo_depth: redo as u32,
            stroke_active: u32::from(doc.stroke_active()),
            last_error_status: error.map_or(PAINT_OK, |e| e.1.status),
            ..Default::default()
        },
        layers,
        history: doc
            .transform_history_actions()
            .or_else(|| doc.liquify_history_actions())
            .unwrap_or_else(|| doc.history_actions())
            .into_iter()
            .enumerate()
            .map(|(depth, action)| PaintHistoryEntry {
                struct_size: std::mem::size_of::<PaintHistoryEntry>() as u32,
                kind: action as u32,
                depth: depth as u32,
                reserved: 0,
            })
            .collect(),
        error: error.map_or_else(String::new, |e| e.1.message.clone()),
    }
}
impl Engine {
    fn prepare_layer_move(
        &mut self,
        ids: Vec<u64>,
        request_id: u64,
        display_scale: f64,
    ) -> ApiResult<()> {
        if ids.is_empty()
            || ids.len() > 4096
            || ids.contains(&0)
            || ids
                .iter()
                .copied()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                != ids.len()
            || request_id == 0
            || !display_scale.is_finite()
            || !(0. < display_scale && display_scale <= 16.)
        {
            return Err(ApiError::invalid("move preparation arguments"));
        }
        self.shared
            .move_preparation_request
            .store(request_id, Ordering::Release);
        self.shared
            .move_preparation
            .lock()
            .map_err(|_| ApiError::internal())?
            .take();
        if self.files.running()
            || self.document.stroke_active()
            || self.document.layer_move_active()
            || self.document.transform_active()
            || self.document.adjustment_active()
            || self.document.liquify_active()
        {
            return Err(ApiError::new(PAINT_BUSY, "document is editing"));
        }
        let generation = self.generation;
        let revision = self.document.revision();
        self.shared.revision.store(revision, Ordering::Release);
        let source = self.document.prepare_layer_move_source(&ids)?;
        let Some(source) = source else {
            *self
                .shared
                .move_preparation
                .lock()
                .map_err(|_| ApiError::internal())? = Some(Arc::new(MovePreparation {
                request_id,
                ids,
                generation,
                revision,
                source: None,
                assets: None,
            }));
            return Ok(());
        };
        let shared = Arc::clone(&self.shared);
        self.pool
            .submit(Priority::Background, move |cancel| {
                let assets = crate::liquify_api::move_preview_assets_cancellable(
                    &source,
                    display_scale,
                    &cancel,
                )
                .ok()
                .map(Arc::new);
                let mut preparation = shared
                    .move_preparation
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                if shared.move_preparation_request.load(Ordering::Acquire) != request_id
                    || shared.generation.load(Ordering::Acquire) != generation
                    || shared.revision.load(Ordering::Acquire) != revision
                {
                    return Err(TaskError::Cancelled);
                }
                *preparation = Some(Arc::new(MovePreparation {
                    request_id,
                    ids,
                    generation,
                    revision,
                    source: assets.as_ref().map(|_| source),
                    assets,
                }));
                drop(preparation);
                shared.notify();
                Ok(())
            })
            .map_err(|error| ApiError::new(PAINT_BUSY, error.to_string()))?;
        Ok(())
    }
    fn clear_layer_move_preparation(&self) -> ApiResult<()> {
        self.shared
            .move_preparation_request
            .fetch_add(1, Ordering::AcqRel);
        self.shared
            .move_preparation
            .lock()
            .map_err(|_| ApiError::internal())?
            .take();
        Ok(())
    }
    fn prepared_layer_move_source(
        &self,
        ids: &[u64],
        revision: u64,
    ) -> Option<Arc<paint_core::ResidentPreviewSource>> {
        let preparation = self
            .shared
            .move_preparation
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()?;
        (preparation.generation == self.generation
            && preparation.revision == revision
            && preparation.ids == ids)
            .then_some(preparation.source.clone())
            .flatten()
    }
    fn default_view(&self) {
        let (width, height) = self.document.dimensions();
        let scale = (f64::from(width) / 1024.)
            .max(f64::from(height) / 1024.)
            .max(1.);
        let mut slots = self.shared.views.lock().unwrap_or_else(|e| e.into_inner());
        let mut removed = Vec::new();
        for slot in slots.iter_mut() {
            slot.request_id += 1;
            slot.generation = self.generation;
            slot.request = None;
            slot.preview_layer = 0;
            slot.filter_preview = None;
            slot.blend_preview = None;
            removed.push(slot.frame.take());
        }
        slots[0].request = Some(RenderRequest {
            region: Region {
                x: 0.,
                y: 0.,
                width: f64::from(width),
                height: f64::from(height),
            },
            width: (f64::from(width) / scale).ceil() as u32,
            height: (f64::from(height) / scale).ceil() as u32,
            format: PixelFormat::SrgbRgba8Premultiplied,
        });
        drop(slots);
        drop(removed);
    }
    fn pixel_revision(&self) -> u64 {
        if self.equivalent_pixels.0 == self.document.revision() {
            self.equivalent_pixels.1
        } else {
            self.document.revision()
        }
    }
    fn selection_only(&self, operation: &Operation) -> bool {
        if matches!(
            operation,
            Operation::Selection(..) | Operation::SelectionPixels(0, ..) | Operation::Wand(..)
        ) {
            return true;
        }
        if self.document.liquify_active() || self.document.transform_active() {
            return false;
        }
        let (undo, _) = self.document.history_depth();
        if let Operation::HistorySelect {
            scope: PAINT_HISTORY_SCOPE_DOCUMENT,
            depth,
            ..
        } = operation
        {
            if *depth == undo {
                return false;
            }
            let actions = self.document.history_actions();
            let lo = undo.min(*depth) + 1;
            let hi = undo.max(*depth);
            return actions.get(lo..=hi).is_some_and(|actions| {
                actions.iter().all(|action| {
                    matches!(
                        action,
                        paint_core::HistoryAction::SelectAll
                            | paint_core::HistoryAction::LayerAlphaSelection
                            | paint_core::HistoryAction::FeatherSelection
                            | paint_core::HistoryAction::Selection
                            | paint_core::HistoryAction::Deselect
                            | paint_core::HistoryAction::InvertSelection
                            | paint_core::HistoryAction::EllipseSelection
                            | paint_core::HistoryAction::LassoSelection
                            | paint_core::HistoryAction::MagicSelection
                            | paint_core::HistoryAction::PolygonSelection
                    )
                })
            });
        }
        let index = match operation {
            Operation::Undo if undo > 0 => undo,
            Operation::Redo => undo + 1,
            _ => return false,
        };
        matches!(
            self.document.history_actions().get(index),
            Some(
                paint_core::HistoryAction::SelectAll
                    | paint_core::HistoryAction::LayerAlphaSelection
                    | paint_core::HistoryAction::FeatherSelection
                    | paint_core::HistoryAction::Selection
                    | paint_core::HistoryAction::Deselect
                    | paint_core::HistoryAction::InvertSelection
                    | paint_core::HistoryAction::EllipseSelection
                    | paint_core::HistoryAction::LassoSelection
                    | paint_core::HistoryAction::MagicSelection
                    | paint_core::HistoryAction::PolygonSelection
            )
        )
    }
    fn execute(&mut self, command: Command) {
        let trace = TraceContext {
            session: Arc::as_ptr(&self.shared) as usize as u64,
            sequence: command.sequence,
            generation: self.generation,
            revision: self.document.revision(),
            ..Default::default()
        };
        let move_kind = match command.operation {
            Operation::LayerMove(kind, ..) => Some(kind),
            _ => None,
        };
        if let Some(kind) = move_kind {
            move_trace::point("command.accept", trace, kind as i64);
        }
        // BEGIN has no pixels to render. Its authoritative target is needed by
        // local geometry immediately; do not wait for the 8 ms service tick.
        let acknowledge_move = matches!(
            command.operation,
            Operation::LayerMove(
                PAINT_LAYER_MOVE_BEGIN
                    | PAINT_LAYER_MOVE_BEGIN_DEFERRED
                    | PAINT_LAYER_MOVE_PICK
                    | PAINT_LAYER_MOVE_PICK_DEFERRED,
                ..
            ) | Operation::LayerMoves(..)
                | Operation::Properties(..)
        );
        let old_revision = self.document.revision();
        let pixel_revision = self.pixel_revision();
        let selection_only = self.selection_only(&command.operation);
        let finish = matches!(command.operation, Operation::End);
        let stroke_command = matches!(
            command.operation,
            Operation::Move(_) | Operation::AirbrushTick(_) | Operation::End
        ) || (matches!(
            command.operation,
            Operation::Begin(..) | Operation::BeginPrepared(..)
        ) && !self.document.stroke_active());
        let liquify_control = matches!(command.operation, Operation::Liquify(kind, _) if !matches!(kind,PAINT_LIQUIFY_DAB|PAINT_LIQUIFY_STROKE_BEGIN|PAINT_LIQUIFY_STROKE_END));
        let barrier = matches!(command.operation, Operation::LayerMove(kind, ..) if kind != PAINT_LAYER_MOVE_UPDATE)
            || matches!(
                command.operation,
                Operation::ResizeCanvas(..)
                    | Operation::TransformLayers(..)
                    | Operation::LayerMoves(..)
            )
            || matches!(command.operation,Operation::Transform(kind,_) if kind!=PAINT_TRANSFORM_UPDATE && kind!=PAINT_TRANSFORM_CHECKPOINT)
            || matches!(
                command.operation,
                Operation::New(..)
                    | Operation::NewWhite(..)
                    | Operation::NewCanvas(..)
                    | Operation::Mask(_)
                    | Operation::Clipping(..)
                    | Operation::MaskLink(..)
                    | Operation::Selection(..)
                    | Operation::SelectionPixels(..)
                    | Operation::Bucket(..)
                    | Operation::Wand(..)
                    | Operation::Drop(..)
                    | Operation::DropBatch(..)
                    | Operation::RemoveBatch(..)
                    | Operation::TextLayer(..)
                    | Operation::PasteLayers(..)
                    | Operation::DuplicateLayers(..)
                    | Operation::MergeLayers(..)
                    | Operation::Adjustment(..)
                    | Operation::ClearSelectedPixels(..)
                    | Operation::CutLayers(..)
                    | Operation::Cancel(_)
                    | Operation::Undo
                    | Operation::HistorySelect { .. }
                    | Operation::Redo
                    | Operation::Remove(_)
                    | Operation::Properties(..)
                    | Operation::Appearance(..)
                    | Operation::FilterLayer(..)
                    | Operation::Blending(..)
                    | Operation::Translate(..)
                    | Operation::PickLayer(..)
                    | Operation::Group(..)
                    | Operation::RenameLayer(..)
                    | Operation::GroupBatch(..)
                    | Operation::Ungroup(..)
                    | Operation::Reparent(..)
                    | Operation::Add(_)
            )
            || liquify_control;
        let task_kind = match &command.operation {
            Operation::Transform(PAINT_TRANSFORM_COMMIT, _) => PAINT_TASK_TRANSFORM,
            Operation::Liquify(PAINT_LIQUIFY_COMMIT, _) => PAINT_TASK_LIQUIFY,
            Operation::Transform(
                PAINT_TRANSFORM_FLIP_IMAGE_HORIZONTAL
                | PAINT_TRANSFORM_FLIP_IMAGE_VERTICAL
                | PAINT_TRANSFORM_ROTATE_IMAGE_CW
                | PAINT_TRANSFORM_ROTATE_IMAGE_CCW,
                _,
            ) => PAINT_TASK_FLIP,
            _ => 0,
        };
        let progress =
            (task_kind != 0).then(|| Arc::new(paint_core::ComputationProgress::default()));
        let previous_progress = if let Some(progress) = &progress {
            *self
                .shared
                .task_progress
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some(TaskProgressState {
                sequence: command.sequence,
                generation: self.generation,
                kind: task_kind,
                started: Instant::now(),
                finished: None,
                status: PAINT_OK,
                progress: Arc::clone(progress),
            });
            self.document
                .set_computation_progress(Some(Arc::clone(progress)))
        } else {
            None
        };
        let result = self.apply(command.operation, command.sequence);
        if progress.is_some() {
            self.document.set_computation_progress(previous_progress);
            if let Some(task) = self
                .shared
                .task_progress
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .as_mut()
            {
                task.finished = Some(Instant::now());
                task.status = result.as_ref().err().map_or(PAINT_OK, |e| e.status);
            }
        }
        if let Some(kind) = move_kind {
            move_trace::point(
                "command.applied",
                TraceContext {
                    revision: self.document.revision(),
                    ..trace
                },
                kind as i64,
            );
            if let Err(error) = &result {
                move_trace::point("command.error", trace, error.status as i64);
            }
        }
        let pending = result.is_ok() && self.document.stroke_input_pending();
        if let Err(error) = result {
            self.command_failed(command.sequence, error, stroke_command);
        }
        if selection_only && old_revision != self.document.revision() {
            self.equivalent_pixels = (self.document.revision(), pixel_revision);
        }
        if barrier
            && !selection_only
            && (old_revision != self.document.revision() || liquify_control)
        {
            self.floor = self.document.revision();
        }
        self.shared
            .revision
            .store(self.document.revision(), Ordering::Release);
        self.shared.floor.store(self.floor, Ordering::Release);
        if pending {
            self.active_input = Some(input_paging::Active {
                sequence: command.sequence,
                finish,
            });
            self.dirty = true;
            return;
        }
        self.completed = command.sequence;
        self.dirty = true;
        if acknowledge_move {
            // Publish errors as well as success. The GUI still checks the exact
            // sequence, generation and active-edit flag before showing a move.
            self.publish_document();
        }
    }
    fn apply(&mut self, operation: Operation, sequence: u64) -> ApiResult<()> {
        if self.document.transform_active()
            && !matches!(
                operation,
                Operation::Transform(..)
                    | Operation::ClearLayerMovePreparation
                    | Operation::TransformLayers(..)
                    | Operation::HistorySelect { .. }
                    | Operation::File(_)
            )
        {
            return Err(ApiError::new(PAINT_BUSY, "transform active"));
        }
        if self.document.liquify_active()
            && !matches!(
                operation,
                Operation::Liquify(..)
                    | Operation::ClearLayerMovePreparation
                    | Operation::HistorySelect { .. }
                    | Operation::File(_)
            )
        {
            return Err(paint_core::Error::Busy.into());
        }
        if self.document.layer_move_active()
            && !matches!(
                operation,
                Operation::LayerMove(..)
                    | Operation::PrepareLayerMove { .. }
                    | Operation::ClearLayerMovePreparation
            )
        {
            return Err(paint_core::Error::Busy.into());
        }
        if self.document.adjustment_active()
            && !matches!(
                operation,
                Operation::Adjustment(..) | Operation::ClearLayerMovePreparation
            )
        {
            return Err(paint_core::Error::Busy.into());
        }
        match operation {
            Operation::Adjustment(action, kind, settings) => {
                if self.files.running() {
                    return Err(paint_core::Error::Busy.into());
                }
                match action {
                    0 => self.document.begin_adjustment(kind)?,
                    1 => self.document.update_adjustment(
                        settings
                            .as_ref()
                            .ok_or(ApiError::invalid("adjustment settings"))?,
                    )?,
                    2 | 3 => {
                        self.modified |= self.document.finish_adjustment(action == 2)?;
                    }
                    _ => return Err(ApiError::invalid("adjustment action")),
                }
            }
            Operation::LayerMoves(ids, deferred) => {
                if self.files.running() {
                    return Err(paint_core::Error::Busy.into());
                }
                let revision = self.document.revision();
                let source = if deferred {
                    self.prepared_layer_move_source(&ids, revision)
                } else {
                    None
                };
                if source.is_some() {
                    self.document.begin_layer_moves_with_source(&ids, source)?;
                } else {
                    self.document.begin_layer_moves(&ids, deferred)?;
                }
            }
            Operation::LayerMove(kind, id, x, y) => match kind {
                PAINT_LAYER_MOVE_BEGIN
                | PAINT_LAYER_MOVE_BEGIN_DEFERRED
                | PAINT_LAYER_MOVE_PICK
                | PAINT_LAYER_MOVE_PICK_DEFERRED => {
                    if self.files.running() {
                        return Err(paint_core::Error::Busy.into());
                    }
                    let target = if kind >= PAINT_LAYER_MOVE_PICK {
                        self.document.pick_layer(x as u32, y as u32, 0, 0)?
                    } else {
                        Some(id)
                    };
                    if let Some(target) = target {
                        let revision = self.document.revision();
                        let source = if kind == PAINT_LAYER_MOVE_BEGIN_DEFERRED
                            || kind == PAINT_LAYER_MOVE_PICK_DEFERRED
                        {
                            self.prepared_layer_move_source(&[target], revision)
                        } else {
                            None
                        };
                        if source.is_some() {
                            self.document
                                .begin_layer_moves_with_source(&[target], source)?;
                        } else {
                            self.document.begin_layer_moves(
                                &[target],
                                kind == PAINT_LAYER_MOVE_BEGIN_DEFERRED
                                    || kind == PAINT_LAYER_MOVE_PICK_DEFERRED,
                            )?;
                        }
                    }
                }
                PAINT_LAYER_MOVE_UPDATE => self.document.update_layer_move(x, y)?,
                PAINT_LAYER_MOVE_COMMIT => {
                    self.document.commit_layer_move(x, y)?;
                    self.modified |= x != 0 || y != 0;
                }
                PAINT_LAYER_MOVE_CANCEL => self.document.cancel_layer_move()?,
                _ => return Err(ApiError::invalid("layer move kind")),
            },
            Operation::PrepareLayerMove {
                ids,
                request_id,
                display_scale,
            } => self.prepare_layer_move(ids, request_id, display_scale)?,
            Operation::ClearLayerMovePreparation => self.clear_layer_move_preparation()?,
            Operation::TransformLayers(ids, deferred) => {
                if self.files.running() {
                    return Err(paint_core::Error::Busy.into());
                }
                if deferred {
                    self.document.begin_transform_layers_deferred(&ids)?;
                } else {
                    self.document.begin_transform_layers(&ids)?;
                }
            }
            Operation::ResizeCanvas(x, y, w, h, dpi, delete, fill) => {
                if self.files.running() {
                    return Err(paint_core::Error::Busy.into());
                }
                self.modified |= self.document.resize_canvas(x, y, w, h, dpi, delete, fill)?;
            }
            Operation::Transform(kind, g) => match kind {
                PAINT_TRANSFORM_BEGIN => self.document.begin_transform()?,
                PAINT_TRANSFORM_ENABLE_RESIDENT => {
                    self.document.enable_transform_deferred()?;
                }
                PAINT_TRANSFORM_FLIP_IMAGE_HORIZONTAL | PAINT_TRANSFORM_FLIP_IMAGE_VERTICAL => {
                    if self.files.running() {
                        return Err(paint_core::Error::Busy.into());
                    }
                    self.document
                        .flip_image(kind == PAINT_TRANSFORM_FLIP_IMAGE_HORIZONTAL)?;
                    self.modified = true;
                }
                PAINT_TRANSFORM_ROTATE_IMAGE_CW | PAINT_TRANSFORM_ROTATE_IMAGE_CCW => {
                    if self.files.running() {
                        return Err(paint_core::Error::Busy.into());
                    }
                    self.document
                        .rotate_image(kind == PAINT_TRANSFORM_ROTATE_IMAGE_CW)?;
                    self.modified = true;
                }
                PAINT_TRANSFORM_UPDATE => self
                    .document
                    .update_transform(g.ok_or_else(|| ApiError::invalid("missing geometry"))?)?,
                PAINT_TRANSFORM_CHECKPOINT => {
                    self.document.checkpoint_transform()?;
                }
                PAINT_TRANSFORM_CANCEL => self.document.cancel_transform()?,
                PAINT_TRANSFORM_COMMIT => {
                    self.modified |= self.document.commit_transform()?;
                }
                PAINT_TRANSFORM_UNDO => {
                    self.document.undo_transform()?;
                }
                PAINT_TRANSFORM_REDO => {
                    self.document.redo_transform()?;
                }
                PAINT_TRANSFORM_RASTERIZE => {
                    self.modified |= self
                        .document
                        .rasterize_image(self.document.active_layer())?;
                }
                _ => return Err(ApiError::invalid("transform kind")),
            },
            Operation::Liquify(kind, dab) => match kind {
                PAINT_LIQUIFY_BEGIN | PAINT_LIQUIFY_BEGIN_DEFERRED => {
                    if self.files.running() {
                        return Err(paint_core::Error::Busy.into());
                    }
                    if kind == PAINT_LIQUIFY_BEGIN_DEFERRED {
                        self.document.begin_liquify_deferred()?;
                    } else {
                        self.document.begin_liquify()?;
                    }
                }
                PAINT_LIQUIFY_DAB => {
                    self.document
                        .liquify_dab(dab.ok_or_else(|| ApiError::invalid("missing dab"))?)?;
                }
                PAINT_LIQUIFY_STROKE_BEGIN => self.document.begin_liquify_stroke()?,
                PAINT_LIQUIFY_STROKE_END => {
                    self.document.end_liquify_stroke()?;
                }
                PAINT_LIQUIFY_UNDO => {
                    self.document.undo_liquify()?;
                }
                PAINT_LIQUIFY_REDO => {
                    self.document.redo_liquify()?;
                }
                PAINT_LIQUIFY_RESET => self.document.reset_liquify()?,
                PAINT_LIQUIFY_CANCEL => self.document.cancel_liquify()?,
                PAINT_LIQUIFY_FOCUS_ON | PAINT_LIQUIFY_FOCUS_OFF => self
                    .document
                    .set_liquify_focus(kind == PAINT_LIQUIFY_FOCUS_ON)?,
                PAINT_LIQUIFY_COMMIT => {
                    self.modified |= self.document.commit_liquify()?;
                }
                _ => return Err(ApiError::invalid("liquify action")),
            },
            Operation::Bucket(options) => {
                self.modified |= self.document.bucket_fill(options)?;
            }
            Operation::Wand(options) => {
                let revision = self.document.revision();
                self.document.select_wand(options)?;
                self.modified |= revision != self.document.revision();
            }
            Operation::File(request) => self.files.start(request, &self.document, self.generation),
            #[cfg(test)]
            Operation::PanicForTest => panic!("actor panic injection"),
            Operation::Mask(id) => {
                self.document.add_mask(id)?;
                self.modified = true;
            }
            Operation::MaskLink(id, linked) => {
                let r = self.document.revision();
                self.document.set_mask_linked(id, linked)?;
                self.modified |= r != self.document.revision();
            }
            Operation::Clipping(id, enabled) => {
                let r = self.document.revision();
                self.document.set_layer_clipping(id, enabled)?;
                self.modified |= r != self.document.revision();
            }
            Operation::SelectionPixels(kind, amount, rgba) => {
                let revision = self.document.revision();
                self.document.edit_selected_pixels(kind, amount, rgba)?;
                self.modified |= revision != self.document.revision();
            }
            Operation::Selection(edit) => {
                let revision = self.document.revision();
                let (w, h) = self.document.dimensions();
                let action = match &edit {
                    crate::selection_api::Edit::Shape(shape, _) => {
                        if shape.kind == paint_core::SelectionKind::Ellipse {
                            paint_core::HistoryAction::EllipseSelection
                        } else {
                            paint_core::HistoryAction::Selection
                        }
                    }
                    crate::selection_api::Edit::Styled(_, _, action) => *action,
                    crate::selection_api::Edit::Layer(..) => {
                        paint_core::HistoryAction::LayerAlphaSelection
                    }
                    crate::selection_api::Edit::All => paint_core::HistoryAction::SelectAll,
                    crate::selection_api::Edit::Clear => paint_core::HistoryAction::Deselect,
                    crate::selection_api::Edit::Invert => {
                        paint_core::HistoryAction::InvertSelection
                    }
                };
                let next = match edit {
                    crate::selection_api::Edit::Shape(shape, op)
                    | crate::selection_api::Edit::Styled(shape, op, _) => {
                        self.document.selection().apply(shape, op, w, h)?
                    }
                    crate::selection_api::Edit::All => paint_core::Selection::all(w, h),
                    crate::selection_api::Edit::Layer(id, op) => {
                        let next = self.document.selection().apply(
                            self.document.layer_alpha_shape(id)?,
                            op,
                            w,
                            h,
                        )?;
                        if next.to_text().len() > 1024 * 1024 {
                            return Err(paint_core::Error::ResourceLimit(
                                "layer alpha selection encoding",
                            )
                            .into());
                        }
                        next
                    }
                    crate::selection_api::Edit::Clear => paint_core::Selection::default(),
                    crate::selection_api::Edit::Invert => {
                        self.document.selection().inverted(w, h)?
                    }
                };
                self.document.set_selection_with_action(next, action)?;
                self.modified |= revision != self.document.revision();
            }
            Operation::DropBatch(ids, target, placement) => {
                let r = self.document.revision();
                self.document.drop_layers(&ids, target, placement)?;
                self.modified |= r != self.document.revision();
            }
            Operation::CopyLayers(ids) => {
                let bytes = self.document.copy_layers(&ids)?;
                *self
                    .shared
                    .clipboard
                    .lock()
                    .map_err(|_| ApiError::invalid("clipboard poisoned"))? =
                    Some((sequence, Arc::new(bytes)));
            }
            Operation::CopySelectedPixels(ids) => {
                let bytes = self.document.copy_selected_pixels(&ids)?;
                *self
                    .shared
                    .clipboard
                    .lock()
                    .map_err(|_| ApiError::invalid("clipboard poisoned"))? =
                    Some((sequence, Arc::new(bytes)));
            }
            Operation::CutLayers(ids, selection_only) => {
                // Acquire the publication destination before the mutation; a
                // poisoned clipboard must not remove document content.
                let mut clipboard = self
                    .shared
                    .clipboard
                    .lock()
                    .map_err(|_| ApiError::invalid("clipboard poisoned"))?;
                let revision = self.document.revision();
                let bytes = self.document.cut_layers(&ids, selection_only)?;
                *clipboard = Some((sequence, Arc::new(bytes)));
                self.modified |= revision != self.document.revision();
            }
            Operation::ClearSelectedPixels(ids) => {
                self.modified |= self.document.clear_selected_pixels(&ids)?;
            }
            Operation::TextLayer(bytes,target) => {
                self.document.set_text_layer(&bytes,target)?;
                self.modified=true;
            }
            Operation::PasteLayers(bytes, target) => {
                self.document.paste_layers(&bytes, target)?;
                self.modified = true;
            }
            Operation::DuplicateLayers(ids) => {
                self.document.duplicate_layers(&ids)?;
                self.modified = true;
            }
            Operation::MergeLayers(ids) => {
                self.document.merge_layers(&ids)?;
                self.modified = true;
            }
            Operation::RemoveBatch(ids, keep) => {
                self.document.remove_layers(&ids, keep)?;
                self.modified = true;
            }
            Operation::Drop(id, target, placement) => {
                let r = self.document.revision();
                self.document.drop_layer(id, target, placement)?;
                self.modified |= r != self.document.revision();
            }
            Operation::Compute(id) => {
                if self.document.stroke_active() || self.files.running() {
                    return Err(paint_core::Error::Busy.into());
                }
                let executor = crate::engine::compute_api::executor(&id);
                self.document.set_compute_executor(executor)?;
            }
            Operation::HistoryLimit(max_commands) => {
                self.document.set_max_history_commands(max_commands)?;
            }
            Operation::NewCanvas(w, h, dpi, white) => {
                self.apply(Operation::New(w, h), sequence)?;
                self.document.initialize_dpi(dpi)?;
                if white {
                    self.document.initialize_white_background()?;
                }
            }
            Operation::NewWhite(w, h) => {
                self.apply(Operation::New(w, h), sequence)?;
                self.document.initialize_white_background()?;
            }
            Operation::New(w, h) => {
                let executor = self.document.compute_executor();
                let mut document = Document::with_storage(
                    w,
                    h,
                    self.document.document_options(),
                    self.document.storage(),
                )?;
                document.set_compute_executor(executor)?;
                self.document = document;
                self.wet_lease.take();
                self.generation += 1;
                self.shared.composition.generation(self.generation);
                self.shared
                    .generation
                    .store(self.generation, Ordering::Release);
                self.shared
                    .revision
                    .store(self.document.revision(), Ordering::Release);
                self.shared.floor.store(0, Ordering::Release);
                self.shared
                    .move_preparation_request
                    .fetch_add(1, Ordering::AcqRel);
                self.shared
                    .move_preparation
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .take();
                self.modified = false;
                self.aborted = false;
                self.floor = 0;
                self.error = None;
                self.default_view();
            }
            Operation::BeginPrepared(ticket, id, tool, background, blend, point) => {
                self.aborted = false;
                let library = ticket.wait()?;
                let preset = library
                    .preset(&id)
                    .ok_or_else(|| ApiError::new(PAINT_NOT_FOUND, "prepared brush preset"))?;
                let mut definition = crate::brush_catalog_api::tool_definition(&preset, tool)?;
                definition.brush.background_color = background;
                definition.write_blend = blend;
                self.apply(
                    Operation::Begin(Box::new(definition), point, tool.layer_id),
                    sequence,
                )?;
            }
            Operation::BindWetTool(tool) => {
                if self.document.stroke_active() {
                    return Err(paint_core::Error::Busy.into());
                }
                self.wet_tool = tool;
            }
            Operation::Begin(brush, point, layer) => {
                self.aborted = false;
                if self.document.stroke_active() {
                    return Err(paint_core::Error::Busy.into());
                }
                let lease = if brush.wet.enabled() {
                    Some(self.wet_tool.lease()?)
                } else {
                    None
                };
                let previous = self.document.active_layer();
                if layer != 0 {
                    self.document.set_active_layer(layer)?;
                }
                let result = if let Some(lease) = &lease {
                    if brush.brush.mode == paint_core::BrushMode::Paint
                        && point.tool != paint_core::Tool::Eraser
                        && brush.dual.enabled()
                        && brush.dual.color().enabled()
                    {
                        self.document.begin_configured_dual_wet_brush_stroke(
                            *brush,
                            point,
                            lease.retained_ink(),
                        )
                    } else {
                        self.document.begin_configured_wet_brush_stroke(
                            *brush,
                            point,
                            lease.retained(),
                        )
                    }
                } else {
                    self.document.begin_brush_stroke(*brush, point)
                };
                if let Err(error) = result {
                    // Selection must follow the actor's immediate state, not a stale UI hint.
                    if self.document.layer(previous).is_some() {
                        self.document.set_active_layer(previous)?;
                    }
                    return Err(error.into());
                }
                self.wet_lease = lease;
            }
            Operation::Move(point) => {
                if self.aborted {
                    return Err(ApiError::new(PAINT_CANCELLED, "stroke rolled back"));
                }
                self.document.begin_stroke_input(point)?;
            }
            Operation::AirbrushTick(point) => {
                if self.aborted {
                    return Err(ApiError::new(PAINT_CANCELLED, "stroke rolled back"));
                }
                self.document.airbrush_tick(point)?;
            }
            Operation::End => {
                if self.aborted {
                    return Err(ApiError::new(PAINT_CANCELLED, "stroke rolled back"));
                }
                self.document.begin_stroke_finish()?;
            }
            Operation::Cancel(overload) => {
                let cancelled = if self.document.stroke_active() {
                    self.document.cancel_stroke()
                } else {
                    Ok(())
                };
                self.wet_lease.take();
                cancelled?;
                self.aborted = true;
                if overload {
                    return Err(ApiError::new(
                        PAINT_LIMIT_EXCEEDED,
                        "input queue full; entire stroke cancelled",
                    ));
                }
            }
            Operation::HistorySelect {
                generation,
                revision,
                scope,
                depth,
            } => {
                let actual_scope = if self.document.transform_active() {
                    PAINT_HISTORY_SCOPE_TRANSFORM
                } else if self.document.liquify_active() {
                    PAINT_HISTORY_SCOPE_LIQUIFY
                } else {
                    PAINT_HISTORY_SCOPE_DOCUMENT
                };
                if self.files.running()
                    || generation != self.generation
                    || revision != self.document.revision()
                    || scope != actual_scope
                {
                    return Err(ApiError::new(PAINT_BUSY, "history selection state changed"));
                }
                match scope {
                    PAINT_HISTORY_SCOPE_DOCUMENT => {
                        self.modified |= self.document.select_history(depth)?
                    }
                    PAINT_HISTORY_SCOPE_LIQUIFY => {
                        self.document.select_liquify_history(depth)?;
                    }
                    PAINT_HISTORY_SCOPE_TRANSFORM => {
                        self.document.select_transform_history(depth)?;
                    }
                    _ => return Err(ApiError::invalid("history scope")),
                }
            }
            Operation::Undo => self.modified |= self.document.undo()?,
            Operation::Redo => self.modified |= self.document.redo()?,
            Operation::Add(name) => {
                self.document.add_layer(name)?;
                self.modified = true;
            }
            Operation::Remove(id) => {
                self.document.remove_layer(id)?;
                self.modified = true;
            }
            Operation::Select(id) => self.document.set_active_layer(id)?,
            Operation::PickLayer(x, y, dx, dy) => {
                let revision = self.document.revision();
                self.document.pick_layer(x, y, dx, dy)?;
                self.modified |= revision != self.document.revision();
            }
            Operation::FilterLayer(id,target,settings,controls,name)=>{
                let revision=self.document.revision();
                self.document.set_filter_layer(id,target,settings,controls,name)?;
                self.modified |= revision!=self.document.revision();
            }
            Operation::Blending(id,mode,opacity,fill,advanced)=>{
                let revision=self.document.revision();
                self.document.set_blending(id,mode,opacity,fill,advanced)?;
                self.modified |= revision!=self.document.revision();
            }
            Operation::Appearance(id, mut value) => {
                if let Some(l)=self.document.layer(id){value.advanced=l.appearance().advanced;}
                let revision = self.document.revision();
                self.document.set_layer_appearance(id, value)?;
                self.modified |= revision != self.document.revision();
            }
            Operation::Translate(id, x, y) => {
                let revision = self.document.revision();
                self.document.move_layer(id, x, y)?;
                self.modified |= revision != self.document.revision();
            }
            Operation::Group(id, name) => {
                self.document.group_layer(id, name)?;
                self.modified = true;
            }
            Operation::RenameLayer(id, name) => {
                let revision = self.document.revision();
                self.document.rename_layer(id, name)?;
                self.modified |= revision != self.document.revision();
            }
            Operation::GroupBatch(ids, name) => {
                self.document.group_layers(&ids, name)?;
                self.modified = true;
            }
            Operation::Ungroup(id) => {
                self.document.ungroup_layer(id)?;
                self.modified = true;
            }
            Operation::Reparent(id, parent) => {
                let revision = self.document.revision();
                self.document.reparent_layer(id, parent)?;
                self.modified |= revision != self.document.revision();
            }
            Operation::Properties(id, properties) => {
                let revision = self.document.revision();
                self.document.set_layer_properties(id, properties)?;
                self.modified |= revision != self.document.revision();
            }
        }
        Ok(())
    }
    fn publish_document(&mut self) {
        if self.dirty && self.document.stroke_page_ready_for_publication() {
            self.publication += 1;
            let mut publication = publish(
                &self.document,
                self.generation,
                self.publication,
                self.completed,
                self.error.as_ref(),
                self.modified,
            );
            publication.committed_strokes = Arc::clone(&self.committed_strokes);
            {
                let previous = self.shared.publication.lock().unwrap_or_else(|e| e.into_inner()).clone();
                if previous.info.document_generation == self.generation {
                    if previous.layers.len() == publication.layers.len()
                        && previous.layers.iter().zip(&publication.layers).all(|(a,b)| a.same_panel(b))
                    {
                        publication.panel_version = previous.panel_version;
                    }
                    if previous.selection == publication.selection {
                        publication.selection_version = previous.selection_version;
                    }
                }
            }
            // Keep only the latest committed tile references. Never checkpoint
            // a partially painted stroke or a temporary editing preview.
            let transient = PAINT_SESSION_LAYER_MOVE | PAINT_SESSION_TRANSFORM
                | PAINT_SESSION_ADJUSTMENT | PAINT_SESSION_LIQUIFY;
            if publication.info.stroke_active == 0 && publication.info.flags & transient == 0 {
                let mut saved = self.shared.recovery.lock().unwrap_or_else(|e| e.into_inner());
                if saved.generation != self.generation || saved.snapshot.revision != publication.info.revision {
                    *saved = Recovery {
                        generation: self.generation,
                        active: self.document.active_layer(),
                        snapshot: self.document.snapshot(),
                    };
                } else {
                    saved.active = self.document.active_layer();
                }
            }
            let publication = Arc::new(publication);
            if publication.resident_preview.is_none() {
                self.shared
                    .transform_preview_assets
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clear();
                self.shared
                    .preview_selection
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .take();
                self.shared
                    .preview_assets
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clear();
            }
            let old = std::mem::replace(
                &mut *self
                    .shared
                    .publication
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()),
                publication,
            );
            drop(old);
            self.shared.notify();
            self.dirty = false;
            move_trace::point(
                "metadata.published",
                TraceContext {
                    session: Arc::as_ptr(&self.shared) as usize as u64,
                    sequence: self.completed,
                    generation: self.generation,
                    revision: self.document.revision(),
                    ..Default::default()
                },
                self.publication as i64,
            );
        }
    }
    fn tick(&mut self) {
        if !self.document.stroke_page_ready_for_publication() {
            return;
        }
        if let Some((document, clear_modified)) = self.files.poll(
            self.generation,
            self.document.revision(),
            self.document.stroke_active(),
            Some(&mut self.document),
        ) {
            if let Some(mut document) = document {
                // Hardware belongs to the session, including file replacement.
                if let Err(error) = document.set_compute_executor(self.document.compute_executor())
                {
                    self.error = Some((self.completed, error.into()));
                    self.dirty = true;
                    return;
                }
                self.document = document;
                self.wet_lease.take();
                self.generation += 1;
                self.shared.composition.generation(self.generation);
                self.floor = 0;
                self.aborted = false;
                self.error = None;
                self.shared
                    .generation
                    .store(self.generation, Ordering::Release);
                self.shared
                    .revision
                    .store(self.document.revision(), Ordering::Release);
                self.shared.floor.store(0, Ordering::Release);
                self.shared
                    .move_preparation
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .take();
                self.default_view();
            }
            if clear_modified {
                self.modified = false;
            }
            self.dirty = true;
        }
        self.publish_document();
        // Capture only after the matching metadata publication is available.
        // A same-tick edit must never pair new pixels with an older publication.
        for mut request in self.shared.composition.take_pending() {
            let result = if request.key.document_generation != self.generation
                || !request.accepts_revision(self.document.revision())
            {
                Err(ApiError::new(
                    PAINT_BUSY,
                    "composition document changed before capture",
                ))
            } else if self.document.transform_active()
                || self.document.adjustment_active()
                || self.document.liquify_active()
                || self.document.layer_move_active()
                || self.files.running()
            {
                Err(ApiError::new(
                    PAINT_UNSUPPORTED,
                    "composition during editing session requires CPU",
                ))
            } else {
                // Capture key and pixels together. Newer pen input does not starve
                // an explicitly negotiated latest-snapshot display request.
                request.key.revision = self.document.revision();
                super::composition::Service::compile(
                    &request,
                    self.document.dimensions(),
                    self.document.revision(),
                    self.document.layers(),
                )
            };
            self.shared
                .composition
                .complete(&request, self.publication, result);
            self.shared.notify();
        }
        for index in 0..4 {
            let revision = self.document.revision();
            let pixel_revision = self.pixel_revision();
            let mut slots = self.shared.views.lock().unwrap_or_else(|e| e.into_inner());
            let slot = &mut slots[index];
            if let Some(frame) = slot
                .frame
                .as_ref()
                .filter(|frame| frame.revision >= pixel_revision && frame.revision < revision)
            {
                // Keep immutable pixel storage alive across stamped publication changes.
                self.frames += 1;
                slot.frame = Some(Arc::new(StampedFrame {
                    id: self.frames,
                    request_id: frame.request_id,
                    generation: frame.generation,
                    revision,
                    frame: Arc::clone(&frame.frame),
                }));
                self.shared.notify();
            }
            let obsolete = self.jobs[index].as_ref().is_some_and(|job| {
                job.request_id != slot.request_id
                    || job.generation != self.generation
                    || job.revision < self.floor
                    || slot.request.is_none()
                    || (slot.preview_layer != 0
                        && (self.document.stroke_active()
                            || job.revision != self.document.revision()))
            });
            if obsolete {
                if let Some(job) = self.jobs[index].take() {
                    move_trace::point("task.obsolete", job.trace, self.floor as i64);
                    self.pool.cancel(&job.ticket);
                }
            }
            if let Some(result) = self.jobs[index]
                .as_ref()
                .and_then(|job| job.ticket.try_take())
            {
                let job = self.jobs[index].take().expect("job exists");
                move_trace::point("task.result", job.trace, if result.is_ok() { 0 } else { 1 });
                match result {
                    Ok(Ok(frame)) => {
                        if job.generation == self.generation
                            && slot.request_id == job.request_id
                            && frame.revision >= self.floor
                            && slot.frame.as_ref().is_none_or(|old| {
                                frame.revision >= old.revision || frame.revision >= pixel_revision
                            })
                        {
                            self.frames += 1;
                            let old = slot.frame.replace(Arc::new(StampedFrame {
                                id: self.frames,
                                request_id: job.request_id,
                                generation: job.generation,
                                revision: if frame.revision >= pixel_revision {
                                    revision
                                } else {
                                    frame.revision
                                },
                                frame: Arc::new(frame),
                            }));
                            self.shared.notify();
                            let published = slot.frame.as_ref().expect("just published");
                            move_trace::point(
                                "frame.published",
                                TraceContext {
                                    frame: published.id,
                                    revision: published.revision,
                                    ..job.trace
                                },
                                0,
                            );
                            drop(slots);
                            drop(old);
                            slots = self.shared.views.lock().unwrap_or_else(|e| e.into_inner());
                        } else {
                            move_trace::point("task.discarded", job.trace, self.floor as i64);
                        }
                    }
                    Err(TaskError::Cancelled) => {
                        move_trace::point("task.cancelled", job.trace, 0);
                    }
                    Ok(Err(error)) => {
                        self.failed_views[index] =
                            Some((job.request_id, job.generation, job.revision));
                        self.error = Some((self.completed, error));
                        self.dirty = true;
                    }
                    Err(error) => {
                        self.failed_views[index] =
                            Some((job.request_id, job.generation, job.revision));
                        self.error = Some((self.completed, task_error(error)));
                        self.dirty = true;
                    }
                }
            }
            let slot = &mut slots[index];
            if self.jobs[index].is_some() || slot.generation != self.generation {
                if let Some(job) = &self.jobs[index] {
                    if job.revision < revision && !self.document.layer_move_active() {
                        move_trace::point("task.wait_old_view", job.trace, revision as i64);
                    }
                }
                continue;
            }
            let Some(request) = slot.request else {
                continue;
            };
            if index < 2
                && (self.document.liquify_deferred()
                    || self.document.layer_move_deferred()
                    || self.document.transform_deferred())
            {
                // The scene graph renders resident sources using the published mesh.
                // No CPU frame jobs or preview colour readbacks while dragging.
                continue;
            }
            if slot.preview_layer != 0 && self.document.stroke_active() {
                continue;
            }
            if slot
                .frame
                .as_ref()
                .is_some_and(|frame| frame.revision == self.document.revision())
            {
                continue;
            }
            let request_id = slot.request_id;
            let preview_layer = slot.preview_layer;
            let filter_preview = slot.filter_preview.clone();
            let blend_preview = slot.blend_preview;
            if self.failed_views[index]
                == Some((request_id, self.generation, self.document.revision()))
            {
                continue;
            }
            drop(slots);
            let trace = TraceContext {
                session: Arc::as_ptr(&self.shared) as usize as u64,
                task: move_trace::id(),
                sequence: self.completed,
                view: index as u32,
                generation: self.generation,
                request: request_id,
                revision,
                frame: 0,
            };
            move_trace::point("task.snapshot_begin", trace, preview_layer as i64);
            let snapshot = if preview_layer == 0 {
                if index < 2 {
                    self.document.liquify_snapshot()
                } else {
                    self.document.snapshot()
                }
            } else {
                match self.document.layer_preview(preview_layer) {
                    Ok(snapshot) => snapshot,
                    Err(_) => continue, // deleted layer; caller disables/replaces this slot
                }
            };
            let snapshot = if let Some((id, settings)) = filter_preview { snapshot.with_filter_preview(id,settings) } else if let Some((layer, blend,settings)) = blend_preview {
                match snapshot.with_blending(layer,blend,settings) {
                    Ok(snapshot) => snapshot,
                    Err(_) => continue,
                }
            } else {
                snapshot
            };
            move_trace::point("task.snapshot_end", trace, 0);
            let renderer = Arc::clone(&self.renderers[index]);
            let interactive_move =
                index < 2 && preview_layer == 0 && self.document.layer_move_active();
            let revision = snapshot.revision;
            let picking = index == 3 && preview_layer == 0;
            let priority = if index == 0 || picking {
                Priority::Interactive
            } else {
                Priority::Background
            };
            move_trace::point("task.enqueue", trace, if interactive_move { 1 } else { 0 });
            if move_trace::enabled() {
                for other in self.jobs.iter().flatten() {
                    move_trace::point("task.concurrent", trace, other.trace.task as i64);
                }
            }
            // Background thumbnails and continuous strokes retain their cadence.
            let consumer = if picking || (index == 0 && !self.document.stroke_active()) {
                self.shared.display_sender.get().cloned()
            } else {
                None
            };
            if let Ok(ticket) = self.pool.submit_waking(priority, consumer, move |token| {
                move_trace::point("task.start", trace, 0);
                let frame = if interactive_move {
                    paint_render::render_interactive(&snapshot, request, &token)
                } else if move_trace::enabled() {
                    let storage_before = snapshot.storage_stats();
                    let (result, diagnostic) =
                        renderer.render_diagnosed(&snapshot, request, &token);
                    let storage_after = snapshot.storage_stats();
                    // These are shared PagePool counters over this task interval, not exclusive I/O time.
                    for (name, value) in [
                        (
                            "storage.page_reads_delta",
                            storage_after
                                .page_reads
                                .saturating_sub(storage_before.page_reads)
                                as i64,
                        ),
                        (
                            "storage.page_writes_delta",
                            storage_after
                                .page_writes
                                .saturating_sub(storage_before.page_writes)
                                as i64,
                        ),
                        (
                            "storage.resident_before",
                            storage_before.resident_tiles as i64,
                        ),
                        (
                            "storage.resident_after",
                            storage_after.resident_tiles as i64,
                        ),
                        ("storage.registered", storage_after.registered_tiles as i64),
                    ] {
                        move_trace::point(name, trace, value);
                    }
                    for (name, value) in [
                        ("renderer.translation_ns", diagnostic.translation_ns as i64),
                        ("renderer.translations", diagnostic.translations as i64),
                        ("renderer.remapped", diagnostic.remapped as i64),
                        (
                            "renderer.translation_reason",
                            diagnostic.translation_reason as i64,
                        ),
                        (
                            "renderer.translation_rejected",
                            diagnostic.translation_rejected as i64,
                        ),
                        ("renderer.lock_ns", diagnostic.lock_ns as i64),
                        ("renderer.setup_ns", diagnostic.setup_ns as i64),
                        (
                            "renderer.compose_lod_blit_ns",
                            diagnostic.compose_lod_blit_ns as i64,
                        ),
                        ("renderer.hits", diagnostic.hits as i64),
                        ("renderer.misses", diagnostic.misses as i64),
                        ("renderer.source_tiles", diagnostic.source_tiles as i64),
                        ("renderer.visible_layers", diagnostic.visible_layers as i64),
                        ("renderer.entries", diagnostic.entries as i64),
                        ("renderer.retained_bytes", diagnostic.retained_bytes as i64),
                        (
                            "renderer.configuration_changed",
                            diagnostic.configuration_changed as i64,
                        ),
                        ("renderer.lod", diagnostic.lod as i64),
                    ] {
                        move_trace::point(name, trace, value);
                    }
                    result
                } else {
                    renderer.render(&snapshot, request, &token)
                };
                move_trace::point("task.end", trace, if frame.is_ok() { 0 } else { 1 });
                match frame {
                    Err(RenderError::Cancelled) => Err(TaskError::Cancelled),
                    result => Ok(result.map_err(render_error)),
                }
            }) {
                move_trace::point("task.ticket", trace, ticket.id() as i64);
                self.jobs[index] = Some(RenderJob {
                    trace,
                    ticket,
                    request_id,
                    generation: self.generation,
                    revision,
                });
            } else {
                move_trace::point("task.enqueue_failed", trace, 0);
            }
        }
    }
}
impl StampedFrame {
    /// One pixel of this already rendered frame, un-premultiplied straight RGBA. Used by the
    /// eyedropper so sampling never touches the document or the history.
    pub fn sample(&self, x: i64, y: i64) -> ApiResult<[f32; 4]> {
        let width = self.frame.width;
        let height = self.frame.height;
        if width == 0 || height == 0 {
            return Err(ApiError::new(PAINT_NOT_FOUND, "frame has no pixels"));
        }
        // Clamp to the rendered region so a pointer just outside still samples the edge pixel.
        // Document pixels and frame pixels differ with zoom, LOD and device scale. Map the
        // document pixel centre through the actual fractional region, without integer overflow.
        let region = self.frame.region;
        let px = (((x as f64 + 0.5 - region.x) / region.width * f64::from(width)).floor())
            .clamp(0., f64::from(width - 1)) as u32;
        let py = (((y as f64 + 0.5 - region.y) / region.height * f64::from(height)).floor())
            .clamp(0., f64::from(height - 1)) as u32;
        let bytes = self.bytes();
        let index = ((py as usize) * (width as usize) + (px as usize)) * 4;
        let Some(pixel) = bytes.get(index..index + 4) else {
            return Err(ApiError::new(PAINT_NOT_FOUND, "frame pixel out of range"));
        };
        let alpha = f32::from(pixel[3]) / 255.;
        if alpha <= 0. {
            return Ok([0.; 4]);
        }
        Ok([
            f32::from(pixel[0]) / 255. / alpha,
            f32::from(pixel[1]) / 255. / alpha,
            f32::from(pixel[2]) / 255. / alpha,
            alpha,
        ])
    }
    pub fn bytes(&self) -> &[u8] {
        match &self.frame.pixels {
            FramePixels::Srgb(bytes) => bytes,
            FramePixels::Linear(_) => unreachable!("display request"),
        }
    }
    pub fn info(&self) -> PaintFrameInfo {
        PaintFrameInfo {
            struct_size: std::mem::size_of::<PaintFrameInfo>() as u32,
            format: PAINT_TILE_RGBA8_SRGB_PREMULTIPLIED,
            document_generation: self.generation,
            revision: self.revision,
            request_id: self.request_id,
            frame_id: self.id,
            pixel_width: self.frame.width,
            pixel_height: self.frame.height,
            x: self.frame.region.x,
            y: self.frame.region.y,
            width: self.frame.region.width,
            height: self.frame.region.height,
            required_bytes: self.bytes().len() as u64,
            reserved: 0,
        }
    }
}

#[cfg(test)]
mod actor_tests {
    use super::*;
    use std::{thread, time::Instant};
    #[test]
    fn move_begin_publications_keep_rejections_and_final_history_authoritative() {
        let session = Session::new(64, 64).unwrap();
        let run = |operation| {
            let sequence = session.submit(operation).unwrap();
            let deadline = Instant::now() + Duration::from_secs(3);
            loop {
                let info = session.info();
                if info.completed_sequence >= sequence {
                    return info;
                }
                assert!(Instant::now() < deadline);
                thread::sleep(Duration::from_millis(1));
            }
        };
        // Picking needs visible content; an empty transparent layer has no hit.
        run(Operation::NewWhite(64, 64));
        // An acknowledgement of a rejected target must never look like BEGIN.
        let rejected = run(Operation::LayerMove(PAINT_LAYER_MOVE_BEGIN, 9999, 0, 0));
        assert_ne!(rejected.last_error_status, PAINT_OK);
        assert_eq!(rejected.flags & PAINT_SESSION_LAYER_MOVE, 0);
        assert_eq!(rejected.undo_depth, 0);
        let rejected = run(Operation::LayerMoves(vec![1, 9999], false));
        assert_eq!(rejected.flags & PAINT_SESSION_LAYER_MOVE, 0);
        assert_eq!(rejected.undo_depth, 0);
        for operation in [
            Operation::LayerMove(PAINT_LAYER_MOVE_BEGIN, 1, 0, 0),
            Operation::LayerMove(PAINT_LAYER_MOVE_PICK, 0, 0, 0),
            Operation::LayerMoves(vec![1], false),
        ] {
            let begun = run(operation);
            assert_ne!(begun.flags & PAINT_SESSION_LAYER_MOVE, 0);
            assert_eq!(begun.active_layer_id, 1);
            assert_eq!(begun.undo_depth, 0);
            run(Operation::LayerMove(PAINT_LAYER_MOVE_UPDATE, 0, 7, 3));
            let cancelled = run(Operation::LayerMove(PAINT_LAYER_MOVE_CANCEL, 0, 0, 0));
            assert_eq!(cancelled.flags & PAINT_SESSION_LAYER_MOVE, 0);
            assert_eq!(cancelled.undo_depth, 0);
        }
        run(Operation::LayerMove(PAINT_LAYER_MOVE_BEGIN, 1, 0, 0));
        let committed = run(Operation::LayerMove(PAINT_LAYER_MOVE_COMMIT, 0, 9, 4));
        assert_eq!(committed.flags & PAINT_SESSION_LAYER_MOVE, 0);
        assert_eq!(committed.undo_depth, 1);
        let restored = run(Operation::Undo);
        assert_eq!(restored.undo_depth, 0);
        assert_eq!(restored.redo_depth, 1);
    }
    #[test]
    fn selection_edits_reuse_pixels_but_keep_stamps_and_next_paint_fresh() {
        let session = Session::new(128, 128).unwrap();
        let run = |operation| {
            let sequence = session.submit(operation).unwrap();
            let start = Instant::now();
            loop {
                let info = session.info();
                assert!(start.elapsed() < Duration::from_secs(5));
                if info.completed_sequence >= sequence {
                    assert_eq!(info.last_error_status, PAINT_OK);
                    if let Ok(frame) = session.frame(0) {
                        if frame.revision == info.revision {
                            break frame;
                        }
                    }
                }
                thread::sleep(Duration::from_millis(1));
            }
        };
        let base = run(Operation::Selection(crate::selection_api::Edit::Clear));
        let floor = session.shared.floor.load(Ordering::Acquire);
        let shape =
            paint_core::SelectionShape::polygon(vec![[0., 0.], [128., 0.], [128., 128.]], true, 0.)
                .unwrap();
        for operation in [
            Operation::Selection(crate::selection_api::Edit::Styled(
                shape,
                paint_core::SelectionOperation::Replace,
                paint_core::HistoryAction::LassoSelection,
            )),
            Operation::Selection(crate::selection_api::Edit::Invert),
            Operation::Undo,
            Operation::Redo,
            Operation::Wand(paint_core::WandSelection {
                x: 0,
                y: 0,
                sample_size: 1,
                tolerance: 10,
                antialias: true,
                contiguous: true,
                all_layers: false,
                operation: paint_core::SelectionOperation::Replace,
            }),
            Operation::Selection(crate::selection_api::Edit::Clear),
        ] {
            let frame = run(operation);
            assert!(Arc::ptr_eq(&base.frame, &frame.frame));
            assert_eq!(frame.info().revision, session.info().revision);
            assert_eq!(session.shared.floor.load(Ordering::Acquire), floor);
        }
        run(Operation::Begin(
            Box::new(paint_core::Brush::default().into()),
            InputPoint::new(40., 40., 1.),
            0,
        ));
        let painted = run(Operation::End);
        assert!(!Arc::ptr_eq(&base.frame, &painted.frame));
        assert_ne!(base.bytes(), painted.bytes());
        let undo = run(Operation::Undo);
        assert!(!Arc::ptr_eq(&painted.frame, &undo.frame));
        assert_eq!(base.bytes(), undo.bytes());
        let recreated = run(Operation::New(64, 64));
        assert_eq!(recreated.frame.width, 64);
        assert!(!Arc::ptr_eq(&base.frame, &recreated.frame));
    }
    #[test]
    fn transform_begin_defers_pixels_and_keeps_selection_pair_across_geometry_updates() {
        let session = Session::new(128, 128).unwrap();
        let run = |operation| {
            let seq = session.submit(operation).unwrap();
            let deadline = Instant::now() + Duration::from_secs(10);
            while session.info().completed_sequence < seq {
                assert!(Instant::now() < deadline);
                thread::sleep(Duration::from_millis(1));
            }
            assert_eq!(session.info().last_error_status, PAINT_OK);
            session.publication()
        };
        run(Operation::Begin(
            Box::new(paint_core::Brush::default().into()),
            InputPoint::new(40., 40., 1.),
            0,
        ));
        run(Operation::End);
        let unselected = run(Operation::TransformLayers(
            vec![session.info().active_layer_id],
            true,
        ));
        let preview = unselected.resident_preview.as_ref().unwrap();
        assert!(
            session.shared.preview_assets.lock().unwrap().is_empty(),
            "unselected BEGIN must publish geometry without encoding legacy pixels"
        );
        let bytes = session
            .transform_resident_assets(preview, 16384, 128 * 1024 * 1024)
            .unwrap();
        assert!(Arc::ptr_eq(
            &bytes,
            &session
                .transform_resident_assets(preview, 16384, 128 * 1024 * 1024)
                .unwrap()
        ));
        run(Operation::Transform(PAINT_TRANSFORM_CANCEL, None));
        assert!(session
            .shared
            .transform_preview_assets
            .lock()
            .unwrap()
            .is_empty());
        let shape =
            paint_core::SelectionShape::polygon(vec![[10., 10.], [90., 10.], [90., 90.]], true, 2.)
                .unwrap();
        run(Operation::Selection(crate::selection_api::Edit::Styled(
            shape,
            paint_core::SelectionOperation::Replace,
            paint_core::HistoryAction::LassoSelection,
        )));
        let publication = run(Operation::TransformLayers(
            vec![session.info().active_layer_id],
            true,
        ));
        let identity = publication.resident_preview.as_ref().unwrap();
        assert!(
            session.shared.preview_assets.lock().unwrap().is_empty(),
            "selected BEGIN must not encode images on the actor"
        );
        let sources = publication.transform_sources.as_ref().unwrap();
        let prepared_id = sources[0].id;
        assert_eq!(sources[1].id, identity.source.id);
        let alternate = session
            .resident_alternate_assets(identity.source.id)
            .unwrap();
        assert_eq!(alternate.0, prepared_id);
        let prepared = alternate.1;
        let full_identity = session
            .transform_source_assets(&sources[1], 16384, 64 * 1024 * 1024)
            .unwrap();
        let full_moving = session
            .transform_source_assets(&sources[0], 16384, 64 * 1024 * 1024)
            .unwrap();
        let identity_bytes = session.resident_assets(identity).unwrap();
        let mut geometry = publication.transform.clone().unwrap();
        for point in &mut geometry.points {
            point[0] += 4.;
        }
        for _ in 0..3 {
            let moved = run(Operation::Transform(
                PAINT_TRANSFORM_UPDATE,
                Some(geometry.clone()),
            ));
            let preview = moved.resident_preview.as_ref().unwrap();
            assert_eq!(preview.source.id, prepared_id);
            assert!(Arc::ptr_eq(
                &full_identity,
                &session
                    .transform_source_assets(&sources[1], 16384, 64 * 1024 * 1024)
                    .unwrap()
            ));
            assert!(Arc::ptr_eq(
                &full_moving,
                &session
                    .transform_source_assets(&sources[0], 16384, 64 * 1024 * 1024)
                    .unwrap()
            ));
            assert!(Arc::ptr_eq(
                &prepared,
                &session.resident_assets(preview).unwrap()
            ));
            let initial = run(Operation::Transform(
                PAINT_TRANSFORM_UPDATE,
                publication.transform.clone(),
            ));
            assert!(Arc::ptr_eq(
                &identity_bytes,
                &session
                    .resident_assets(initial.resident_preview.as_ref().unwrap())
                    .unwrap()
            ));
            assert_eq!(session.shared.preview_assets.lock().unwrap().len(), 2);
        }
        run(Operation::Transform(PAINT_TRANSFORM_CANCEL, None));
        assert!(session.shared.preview_assets.lock().unwrap().is_empty());
    }
    #[test]
    fn resident_preview_keeps_render_floor_but_controls_advance_it() {
        let session = Session::new(128, 128).unwrap();
        let run = |operation| {
            let seq = session.submit(operation).unwrap();
            let deadline = Instant::now() + Duration::from_secs(3);
            while session.info().completed_sequence < seq {
                assert!(Instant::now() < deadline);
                thread::sleep(Duration::from_millis(1));
            }
            assert_eq!(session.info().last_error_status, PAINT_OK);
            session.info()
        };
        run(Operation::Begin(
            Box::new(paint_core::Brush::default().into()),
            paint_core::InputPoint::new(40., 40., 1.),
            0,
        ));
        run(Operation::End);
        run(Operation::Liquify(PAINT_LIQUIFY_BEGIN, None));
        let floor = session.shared.floor.load(Ordering::Acquire);
        let dab = paint_core::LiquifyDab {
            tool: 0,
            radius: 24.,
            strength: 0.5,
            density: 1.,
            speed: 1.,
            pressure_enabled: false,
            from: paint_core::InputPoint::new(40., 40., 1.),
            to: paint_core::InputPoint::new(48., 44., 1.),
            elapsed_ms: 16.,
        };
        let preview = run(Operation::Liquify(PAINT_LIQUIFY_DAB, Some(dab)));
        assert!(preview.revision > floor);
        assert_eq!(session.shared.floor.load(Ordering::Acquire), floor);
        let committed = run(Operation::Liquify(PAINT_LIQUIFY_COMMIT, None));
        assert_eq!(
            session.shared.floor.load(Ordering::Acquire),
            committed.revision
        );
        run(Operation::Liquify(PAINT_LIQUIFY_BEGIN, None));
        run(Operation::Liquify(PAINT_LIQUIFY_DAB, Some(dab)));
        let reset = run(Operation::Liquify(PAINT_LIQUIFY_RESET, None));
        assert_eq!(session.shared.floor.load(Ordering::Acquire), reset.revision);
        run(Operation::Liquify(PAINT_LIQUIFY_DAB, Some(dab)));
        let cancelled = run(Operation::Liquify(PAINT_LIQUIFY_CANCEL, None));
        assert_eq!(
            session.shared.floor.load(Ordering::Acquire),
            cancelled.revision
        );
        run(Operation::LayerMove(PAINT_LAYER_MOVE_BEGIN, 1, 0, 0));
        let floor = session.shared.floor.load(Ordering::Acquire);
        let preview = run(Operation::LayerMove(PAINT_LAYER_MOVE_UPDATE, 0, 10, 2));
        assert!(preview.revision > floor);
        assert_eq!(session.shared.floor.load(Ordering::Acquire), floor);
        let committed = run(Operation::LayerMove(PAINT_LAYER_MOVE_COMMIT, 0, 11, 3));
        assert_eq!(
            session.shared.floor.load(Ordering::Acquire),
            committed.revision
        );
    }
    #[test]
    fn eyedropper_maps_document_pixels_to_scaled_fractional_viewports() {
        let mut frame = StampedFrame {
            id: 1,
            request_id: 1,
            generation: 1,
            revision: 1,
            frame: Arc::new(RenderFrame {
                region: Region {
                    x: 10.25,
                    y: 20.25,
                    width: 2.,
                    height: 2.,
                },
                width: 2,
                height: 2,
                revision: 1,
                lod: 1,
                pixels: FramePixels::Srgb(vec![
                    255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 64, 32, 0, 128,
                ]),
            }),
        };
        assert_eq!(frame.sample(10, 20).unwrap(), [1., 0., 0., 1.]);
        assert_eq!(frame.sample(11, 20).unwrap(), [0., 1., 0., 1.]);
        // Downscaled output: each output pixel represents two document pixels per axis.
        Arc::get_mut(&mut frame.frame).unwrap().region.width = 4.;
        Arc::get_mut(&mut frame.frame).unwrap().region.height = 4.;
        assert_eq!(frame.sample(12, 20).unwrap(), [0., 1., 0., 1.]);
        assert_eq!(frame.sample(10, 22).unwrap(), [0., 0., 1., 1.]);
        // Enlarged/DPI output: two output pixels per document pixel, with a fractional origin.
        Arc::get_mut(&mut frame.frame).unwrap().region.width = 1.;
        Arc::get_mut(&mut frame.frame).unwrap().region.height = 1.;
        assert_eq!(frame.sample(10, 20).unwrap(), [1., 0., 0., 1.]);
        assert_eq!(frame.sample(i64::MIN, i64::MIN).unwrap(), [1., 0., 0., 1.]);
        let edge = frame.sample(i64::MAX, i64::MAX).unwrap();
        assert_eq!(edge, [0.5, 0.25, 0., 128. / 255.]);
    }
    #[test]
    fn panicked_session_reports_failure_and_remains_releasable() {
        let session = Session::new(64, 64).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        let seq = session.submit(Operation::Add("unsaved".into())).unwrap();
        while session.info().completed_sequence < seq {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(1));
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recover.ora");
        assert!(session.recover_to(&path).is_err());
        session.submit(Operation::PanicForTest).unwrap();
        while session.sender.state() != WorkerState::Panicked {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(1));
        }
        let info = session.info();
        assert_ne!(info.flags & PAINT_SESSION_FAILED, 0);
        assert_eq!(info.flags & PAINT_SESSION_RUNNING, 0);
        assert_eq!(info.last_error_status, PAINT_INTERNAL_ERROR);
        assert!(session
            .execution_error(info.last_error_sequence)
            .unwrap()
            .contains("quarantined"));
        assert_eq!(
            session.submit(Operation::New(32, 32)).unwrap_err().status,
            PAINT_INTERNAL_ERROR
        );
        session.recover_to(&path).unwrap();
        assert!(session.recover_to(&path).is_err());
        let restored = paint_io::load(&path, &Default::default()).unwrap();
        assert!(restored.layers().iter().any(|layer| layer.name() == "unsaved"));
        assert_eq!(session.frame(0).unwrap_err().status, PAINT_INTERNAL_ERROR);
        assert_eq!(
            session
                .viewport(PaintViewport::default())
                .unwrap_err()
                .status,
            PAINT_INTERNAL_ERROR
        );
        session.stop();
    }
}

#[cfg(test)]
#[path = "session_wet_tests.rs"]
mod wet_tests;
