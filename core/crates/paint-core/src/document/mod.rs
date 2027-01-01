use crate::{
    history::{Command, History, StoredCommand, TileChange},
    Brush, BrushDefinition, BrushMode, BrushProgram, Error, InputPoint, Layer, LayerId,
    LayerProperties, Pixel, Result, Tile, TileCoord, Tool, TILE_BYTES, TILE_SIZE,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

pub const MAX_DIMENSION: u32 = 1_000_000;
const MAX_DABS_PER_SEGMENT: usize = crate::MAX_INPUT_PAGE_DABS;
const MAX_PIXEL_VISITS_PER_SEGMENT: usize = crate::MAX_INPUT_PAGE_VISITS;
mod batch;
mod canvas_resize;
mod row_samples;
use row_samples::RowSamples;
#[path = "stroke/document_input_paging.rs"]
mod input_paging;
pub use input_paging::StrokePageResult;
mod adjustment;
#[path = "stroke/brush_dual_paint.rs"]
mod dual_paint;
pub(crate) mod groups;
mod layer_actions;
#[cfg(test)]
#[path = "tools/liquify_result_history_tests.rs"]
mod liquify_result_history_tests;
#[path = "stroke/document_outline.rs"]
mod outline;
mod selection_actions;
mod selection_alpha;
mod selection_pixels;
pub use adjustment::Adjustment;
#[path = "stroke/document_taper.rs"]
mod taper;
mod transform;
#[cfg(test)]
mod transform_result_history_tests;
pub use transform::{PlacedImage, TransformDisplayGeometry, TransformGeometry};

#[derive(Clone, Copy, Debug)]
pub struct DocumentOptions {
    /// Logical live tiles. Pixel residency has a separate cache budget.
    pub max_document_tiles: usize,
    pub max_resident_tiles: usize,
    pub max_scratch_bytes: u64,
    /// Retained in-memory history accounting. Oversized commands use lossless
    /// encoding and bounded temporary disk storage, not stroke rejection.
    /// Completed large liquify results charge reference metadata here; their
    /// pixels share the document residency and scratch budgets.
    pub max_history_bytes: usize,
    pub max_history_commands: usize,
}

#[cfg(test)]
#[path = "tests/mod_history_failure_tests.rs"]
mod history_failure_tests;

impl Default for DocumentOptions {
    fn default() -> Self {
        Self {
            max_document_tiles: 1_000_000,
            max_resident_tiles: 4096,
            max_scratch_bytes: 8 * 1024 * 1024 * 1024,
            max_history_bytes: 64 * 1024 * 1024,
            max_history_commands: 100,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DirtyTiles {
    pub all: bool,
    pub tiles: BTreeSet<TileCoord>,
}

/// Cloning snapshots copies only layer metadata and Arc references, never pixel buffers.
/// Consumers must release old snapshots; external snapshots are outside the history budget.
#[derive(Clone, Debug)]
pub struct DocumentSnapshot {
    pub width: u32,
    pub height: u32,
    pub dpi: u32,
    pub bit_depth: u16,
    pub revision: u64,
    layers: Vec<Layer>,
    selection: crate::Selection,
    pool: Arc<crate::page_pool::PagePool>,
}

impl DocumentSnapshot {
    pub fn with_filter_preview(mut self, id: u64, settings: Adjustment) -> Self {
        if let Some(layer) = self.layers.iter_mut().find(|l| l.id == id) {
            if layer
                .adjustment_filter()
                .is_some_and(|f| f.kind == settings.kind)
                && settings.validate().is_ok()
            {
                layer.filter = Some(Arc::new(settings));
            }
        }
        self
    }
    /// Temporary appearance override; shares all pixels and never changes the document/history.
    pub fn with_layer_blend(self, id: LayerId, blend: crate::BlendMode) -> Result<Self> {
        self.with_blending(id, blend, None)
    }
    pub fn with_blending(
        mut self,
        id: LayerId,
        blend: crate::BlendMode,
        settings: Option<(f32, f32, [u32; 9])>,
    ) -> Result<Self> {
        let layer = self
            .layers
            .iter_mut()
            .find(|layer| layer.id == id && !layer.mask)
            .ok_or(Error::InvalidArgument(
                "blend preview requires a non-mask layer",
            ))?;
        if blend == crate::BlendMode::PassThrough && !layer.group {
            return Err(Error::InvalidArgument("pass through requires a group"));
        }
        layer.appearance.blend = blend;
        if let Some((opacity, fill, advanced)) = settings {
            if !(0.0..=1.0).contains(&opacity) {
                return Err(Error::InvalidArgument("opacity"));
            }
            layer.properties.opacity = opacity;
            layer.appearance.fill = fill;
            layer.appearance.advanced = advanced;
            layer.appearance.validate()?;
        }
        Ok(self)
    }
    pub fn selection(&self) -> &crate::Selection {
        &self.selection
    }
    pub fn layers(&self) -> &[Layer] {
        &self.layers
    }

    /// Reference normal composition for sampling/tests, not a frame renderer.
    /// Convenience reference sampler; use try_pixel for fallible storage.
    pub fn pixel(&self, x: u32, y: u32) -> Pixel {
        self.try_pixel(x, y)
            .expect("document read failed; use try_pixel")
    }
    pub fn try_pixel(&self, x: u32, y: u32) -> Result<Pixel> {
        if x >= self.width || y >= self.height {
            return Ok(Pixel::TRANSPARENT);
        }
        composite(&self.layers, x, y)
    }
    pub fn read_row(&self, x: u32, y: u32, count: u32) -> Result<Vec<Pixel>> {
        if y >= self.height || x.checked_add(count).is_none_or(|end| end > self.width) {
            return Err(Error::InvalidArgument("row outside document"));
        }
        composite_row(&self.layers, x, y, count)
    }
    /// Exact composition at ordered canvas coordinates, including duplicates.
    /// Display renderers can skip unused source pixels without changing blend rules.
    pub fn read_sampled_row(&self, xs: &[u32], y: u32) -> Result<Vec<Pixel>> {
        if y >= self.height
            || xs.len() > MAX_DIMENSION as usize
            || xs.iter().any(|x| *x >= self.width)
            || xs.windows(2).any(|pair| pair[0] > pair[1])
        {
            return Err(Error::InvalidArgument(
                "samples outside ordered document row",
            ));
        }
        if xs.is_empty() {
            return Ok(Vec::new());
        }
        composite_samples(&self.layers, RowSamples::Sparse(xs), y)
    }
    pub fn storage_stats(&self) -> crate::StorageStats {
        self.pool.stats()
    }
    pub fn trim_storage(&self) -> Result<()> {
        self.pool.trim()
    }
}

#[cfg(test)]
include!("tests/mod_cases.rs");

#[derive(Debug)]
struct Stroke {
    gpu_stroke_id: u64,
    // Reuse full-colour output allocations only within this stroke.
    rgba_scratch: std::sync::Mutex<Vec<Vec<Pixel>>>,
    tip_direction_anchor: InputPoint,
    tip_direction: Option<f64>,
    initial_direction: Option<f64>,
    layer: LayerId,
    brush: Brush,
    program: BrushProgram,
    last: InputPoint,
    path_filter: Option<crate::brush_smoothing::PathFilter>,
    last_dab: InputPoint,
    last_carrier: InputPoint,
    random_index: u64,
    random_stroke: u64,
    random_child: u32,
    dual_next: f64,
    dual_index: u64,
    dual_last: InputPoint,
    airbrush_last_ns: u64,
    paper_cache: Option<([u32; 2], Arc<Vec<f32>>)>,
    airbrush_tick: bool,
    sprayed: bool,
    speed: f32,
    fade_index: u32,
    dual_coverage: BTreeMap<TileCoord, Arc<Tile>>,
    stamp_field: BTreeMap<TileCoord, Arc<Tile>>,
    wet_primary_field: BTreeMap<TileCoord, Arc<Tile>>,
    wet_secondary_field: BTreeMap<TileCoord, Arc<Tile>>,
    shape_sample: crate::brush_shape_jitter::ShapeSample,
    transfer_sample: crate::TransferSample,
    color_sample: Pixel,
    wet: Option<wet::WetStroke>,
    distance_to_next: f64,
    direction: Option<f64>,
    before: BTreeMap<TileCoord, Option<Arc<Tile>>>,
    coverage: BTreeMap<TileCoord, Arc<Tile>>,
    mask_paint: Option<(f32, f32)>,
    first_dab: bool,
    solid_tiles: Vec<(Pixel, Arc<Tile>)>,
    coverage_erase: bool,
    coverage_tool_stable: bool,
    taper: Option<taper::TailReplay>,
    outline: Option<outline::OutlineStroke>,
    taper_factors: crate::TaperFactors,
    path_distance: f64,
    dab_distance: f64,
}

#[derive(Debug)]
pub struct Document {
    computation_progress: Option<Arc<ComputationProgress>>,
    compute: Arc<dyn paint_ops::Executor>,
    pool: Arc<crate::page_pool::PagePool>,
    width: u32,
    height: u32,
    dpi: u32,
    bit_depth: u16,
    layers: Vec<Layer>,
    active_layer: LayerId,
    next_layer_id: LayerId,
    options: DocumentOptions,
    history: History,
    stroke: Option<Stroke>,
    pending_input: Option<input_paging::PendingInput>,
    random_serial: u64,
    #[cfg(test)]
    reference_round_path: bool,
    #[cfg(test)]
    reference_mix_path: bool,
    #[cfg(test)]
    reference_color_tiles: bool,
    #[cfg(test)]
    reference_wet_fields: bool,
    #[cfg(test)]
    taper_reference_endpoint: Option<f64>,
    #[cfg(test)]
    stagnant_mix_skips: usize,
    liquify: Option<liquify::LiquifyState>,
    transform: Option<transform::TransformState>,
    layer_move: Option<layer_move::LayerMoveState>,
    adjustment: Option<adjustment::AdjustmentState>,
    revision: u64,
    dirty: DirtyTiles,
    selection: crate::Selection,
    selection_cache: crate::selection::SelectionCoverageCache,
}

#[path = "tools/bucket.rs"]
mod bucket;
#[path = "tools/color_region.rs"]
mod color_region;
pub use bucket::BucketFill;
#[path = "tools/wand.rs"]
mod wand;
pub use wand::WandSelection;
mod history_travel;
mod progress;
pub use progress::{ComputationPhase, ComputationProgress, ComputationSnapshot};
#[path = "tools/layer_move.rs"]
mod layer_move;
#[path = "tools/liquify.rs"]
mod liquify;
#[path = "tools/round_paint.rs"]
mod round_paint;
pub(crate) use round_paint::round_coverage;
#[path = "tools/smudge.rs"]
mod smudge;
#[path = "stroke/document_wet.rs"]
mod wet;
pub use liquify::{LiquifyDab, LiquifyPreview, LiquifyPreviewSource};
/// Shared resident presentation packet; original names remain source-compatible.
pub type ResidentPreview = LiquifyPreview;
pub type ResidentPreviewSource = LiquifyPreviewSource;

fn composite(layers: &[Layer], x: u32, y: u32) -> Result<Pixel> {
    if layers.iter().any(|l| {
        l.group || l.mask || l.clipped || l.filter.is_some() || l.appearance.advanced != [0; 9]
    }) {
        return Ok(composite_row(layers, x, y, 1)?[0]);
    }
    layers
        .iter()
        .filter(|l| l.properties.visible && l.properties.opacity * l.appearance.fill > 0.)
        .try_fold(Pixel::TRANSPARENT, |destination, layer| {
            Ok(crate::blend_pixel(
                layer
                    .canvas_pixel(x, y)?
                    .scaled(layer.properties.opacity * layer.appearance.fill),
                destination,
                layer.appearance.blend,
                x,
                y,
                u64::from(layer.appearance.dissolve_seed),
            ))
        })
}

/// Batch pins keep disk access outside the pixel loop.
fn composite_row(layers: &[Layer], x: u32, y: u32, count: u32) -> Result<Vec<Pixel>> {
    composite_samples(layers, RowSamples::Dense { x, count }, y)
}

fn composite_samples(layers: &[Layer], samples: RowSamples<'_>, y: u32) -> Result<Vec<Pixel>> {
    if layers.iter().any(|l| {
        l.group || l.mask || l.clipped || l.filter.is_some() || l.appearance.advanced != [0; 9]
    }) {
        return groups::composite_samples(layers, samples, y);
    }
    let mut output = vec![Pixel::TRANSPARENT; samples.len()];
    for layer in layers
        .iter()
        .filter(|l| l.properties.visible && l.properties.opacity * l.appearance.fill > 0.)
    {
        let row = samples.read(layer, y)?;
        for (i, (destination, source)) in output.iter_mut().zip(row).enumerate() {
            *destination = crate::blend_pixel(
                source.scaled(layer.properties.opacity * layer.appearance.fill),
                *destination,
                layer.appearance.blend,
                samples.x(i),
                y,
                u64::from(layer.appearance.dissolve_seed),
            );
        }
    }
    Ok(output)
}

impl Document {
    /// Import is construction, not a stream of undo commands. No partial document escapes.
    pub fn from_import(
        width: u32,
        height: u32,
        layers: Vec<crate::ImportedLayer>,
        active: usize,
        options: DocumentOptions,
    ) -> Result<Self> {
        Self::from_import_with_storage(
            width,
            height,
            layers,
            active,
            options,
            paint_storage::ScratchSpace::system(),
        )
    }
    pub fn from_import_with_storage(
        width: u32,
        height: u32,
        layers: Vec<crate::ImportedLayer>,
        active: usize,
        options: DocumentOptions,
        storage: Arc<paint_storage::ScratchSpace>,
    ) -> Result<Self> {
        Self::from_import_with_appearance(width, height, layers, active, options, storage, None)
    }
    // Import keeps explicit resource/storage configuration; this additive entry
    // point also carries optional versioned layer metadata.
    #[allow(clippy::too_many_arguments)]
    pub fn from_import_with_appearance(
        width: u32,
        height: u32,
        layers: Vec<crate::ImportedLayer>,
        active: usize,
        options: DocumentOptions,
        storage: Arc<paint_storage::ScratchSpace>,
        appearances: Option<Vec<crate::LayerAppearance>>,
    ) -> Result<Self> {
        if appearances
            .as_ref()
            .is_some_and(|a| a.len() != layers.len())
        {
            return Err(Error::InvalidArgument("appearance count"));
        }
        let mut document = Self::with_storage(width, height, options, storage)?;
        if layers.len() > 4096
            || (layers.is_empty() && active != 0)
            || (!layers.is_empty() && active >= layers.len())
        {
            return Err(Error::InvalidArgument(
                "invalid imported layer count or active layer",
            ));
        }
        document.layers.clear();
        let mut count = 0;
        for (index, imported) in layers.into_iter().enumerate() {
            if imported.name.is_empty()
                || imported.name.len() > 1024
                || imported.name.contains('\0')
                || !imported.properties.opacity.is_finite()
                || !(0.0..=1.0).contains(&imported.properties.opacity)
            {
                return Err(Error::InvalidArgument("invalid imported layer metadata"));
            }
            let mut layer = Layer::new(index as u64 + 1, imported.name);
            layer.properties = imported.properties;
            if let Some(a) = &appearances {
                a[index].validate()?;
                layer.appearance = a[index];
            }
            for (coord, tile) in imported.tiles {
                let x = u64::from(coord.x) * u64::from(TILE_SIZE);
                let y = u64::from(coord.y) * u64::from(TILE_SIZE);
                if appearances.is_none() && (x >= u64::from(width) || y >= u64::from(height)) {
                    return Err(Error::InvalidArgument("imported tile outside document"));
                }
                if coord.signed_x().unsigned_abs() > MAX_DIMENSION.div_ceil(64) * 2
                    || coord.signed_y().unsigned_abs() > MAX_DIMENSION.div_ceil(64) * 2
                {
                    return Err(Error::InvalidArgument("local tile coordinate limit"));
                }
                let pixels = tile.try_pixels()?;
                for row in 0..TILE_SIZE {
                    for col in 0..TILE_SIZE {
                        if appearances.is_none()
                            && (x + u64::from(col) >= u64::from(width)
                                || y + u64::from(row) >= u64::from(height))
                            && pixels[(row * TILE_SIZE + col) as usize].alpha() != 0.
                        {
                            return Err(Error::InvalidArgument("imported pixels outside document"));
                        }
                    }
                }
                {
                    count += 1;
                    if count > options.max_document_tiles {
                        return Err(Error::ResourceLimit("imported tile budget"));
                    }
                    drop(pixels);
                    let tile = Arc::new(tile);
                    document.pool.attach(&tile)?;
                    layer.tiles.insert(coord, tile);
                }
            }
            document.layers.push(layer);
        }
        document.active_layer = if document.layers.is_empty() {
            0
        } else {
            active as u64 + 1
        };
        document.next_layer_id = document.layers.len() as u64 + 1;
        Ok(document)
    }
    pub fn new(width: u32, height: u32) -> Result<Self> {
        Self::with_options(width, height, DocumentOptions::default())
    }

    pub fn with_options(width: u32, height: u32, options: DocumentOptions) -> Result<Self> {
        Self::with_storage(
            width,
            height,
            options,
            paint_storage::ScratchSpace::system(),
        )
    }
    pub fn with_storage(
        width: u32,
        height: u32,
        options: DocumentOptions,
        storage: Arc<paint_storage::ScratchSpace>,
    ) -> Result<Self> {
        if width == 0 || height == 0 || width > MAX_DIMENSION || height > MAX_DIMENSION {
            return Err(Error::InvalidArgument("dimensions must be 1..=1,000,000"));
        }
        if options.max_document_tiles == 0
            || options.max_document_tiles > 1_000_000
            || options.max_resident_tiles == 0
            || options.max_resident_tiles > 16_777_216
            || options.max_scratch_bytes < 65552
            || options.max_scratch_bytes > 64 * 1024 * 1024 * 1024
            || options.max_history_bytes < 2 * TILE_BYTES + 256
            || options.max_history_bytes as u64 > 4 * 1024 * 1024 * 1024_u64
            || options.max_history_commands == 0
        {
            return Err(Error::InvalidArgument("invalid document/history budget"));
        }
        Ok(Self {
            computation_progress: None,
            pool: crate::page_pool::PagePool::with_storage(
                options.max_resident_tiles,
                options.max_scratch_bytes,
                storage,
            ),
            compute: Arc::new(paint_ops::Cpu),
            width,
            height,
            dpi: 72,
            bit_depth: 32,
            layers: vec![Layer::new(1, "背景".into())],
            active_layer: 1,
            next_layer_id: 2,
            options,
            history: History::default(),
            stroke: None,
            pending_input: None,
            random_serial: 0,
            #[cfg(test)]
            reference_round_path: false,
            #[cfg(test)]
            reference_mix_path: false,
            #[cfg(test)]
            reference_color_tiles: false,
            #[cfg(test)]
            reference_wet_fields: false,
            #[cfg(test)]
            taper_reference_endpoint: None,
            #[cfg(test)]
            stagnant_mix_skips: 0,
            liquify: None,
            transform: None,
            layer_move: None,
            adjustment: None,
            selection: crate::Selection::default(),
            selection_cache: Default::default(),
            revision: 0,
            dirty: DirtyTiles {
                all: true,
                tiles: BTreeSet::new(),
            },
        })
    }

    /// Construction-only background; O(1) even for million-pixel dimensions.
    pub fn initialize_white_background(&mut self) -> Result<()> {
        self.idle()?;
        if self.revision != 0 || self.layers.len() != 1 || self.tile_count() != 0 {
            return Err(Error::InvalidArgument("background requires new document"));
        }
        self.layers[0].name = "背景".into();
        self.layers[0].white = (self.width, self.height);
        Ok(())
    }
    pub fn document_options(&self) -> DocumentOptions {
        self.options
    }
    pub fn storage(&self) -> Arc<paint_storage::ScratchSpace> {
        self.pool.storage()
    }
    pub fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }
    pub fn layers(&self) -> &[Layer] {
        &self.layers
    }
    pub fn layer(&self, id: LayerId) -> Option<&Layer> {
        self.layers.iter().find(|l| l.id == id)
    }
    pub fn active_layer(&self) -> LayerId {
        self.active_layer
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn selection(&self) -> &crate::Selection {
        &self.selection
    }
    /// Apply an already-rasterized selection shape.
    pub fn set_selection_path(
        &mut self,
        shape: crate::SelectionShape,
        operation: crate::SelectionOperation,
        action: crate::HistoryAction,
    ) -> Result<()> {
        let (width, height) = (self.width, self.height);
        let next = self.selection.apply(shape, operation, width, height)?;
        self.set_selection_with_action(next, action)
    }
    /// Freehand lasso: rasterize the closed path and apply it.
    pub fn set_selection(&mut self, selection: crate::Selection) -> Result<()> {
        self.set_selection_with_action(selection, crate::HistoryAction::Selection)
    }
    pub fn set_selection_with_action(
        &mut self,
        selection: crate::Selection,
        action: crate::HistoryAction,
    ) -> Result<()> {
        self.idle()?;
        if self.selection == selection {
            return Ok(());
        }
        self.commit_with_action(
            Command::Selection {
                before: self.selection.clone(),
                after: selection.clone(),
            },
            action,
        )?;
        self.selection = selection;
        self.selection_cache.clear();
        self.bump_revision();
        Ok(())
    }
    pub fn initialize_selection(&mut self, selection: crate::Selection) -> Result<()> {
        self.idle()?;
        if self.revision != 0 || self.history_depth() != (0, 0) {
            return Err(Error::InvalidArgument(
                "selection initialization after edits",
            ));
        }
        self.selection = selection;
        self.selection_cache.clear();
        Ok(())
    }
    pub fn tile_count(&self) -> usize {
        self.layers.iter().map(Layer::retained_tile_count).sum()
    }
    pub fn history_depth(&self) -> (usize, usize) {
        (self.history.undo.len(), self.history.redo.len())
    }
    pub fn history_actions(&self) -> Vec<crate::HistoryAction> {
        let mut actions = vec![if self.history.evicted {
            crate::HistoryAction::Truncated
        } else {
            crate::HistoryAction::Initial
        }];
        actions.extend(
            self.history
                .undo
                .iter()
                .chain(self.history.redo.iter().rev())
                .map(StoredCommand::action),
        );
        actions
    }
    pub fn history_bytes(&self) -> usize {
        self.history.bytes
    }
    pub fn history_disk_bytes(&self) -> u64 {
        self.history.disk_bytes
    }
    /// Retarget the per-document command limit. A smaller limit evicts the oldest undo records
    /// immediately and marks the original boundary unreachable; a larger limit only affects
    /// future commits. Rejected while a stroke is being recorded so history stays consistent.
    pub fn set_max_history_commands(&mut self, max_commands: usize) -> Result<()> {
        if max_commands == 0 {
            return Err(Error::InvalidArgument("history limit must be positive"));
        }
        if self.stroke.is_some() {
            return Err(Error::Busy);
        }
        self.options.max_history_commands = max_commands;
        self.history.apply_command_limit(max_commands);
        Ok(())
    }
    pub fn stroke_active(&self) -> bool {
        self.stroke.is_some()
    }
    pub fn last_input(&self) -> Option<InputPoint> {
        self.stroke.as_ref().map(|s| s.last)
    }

    pub fn take_dirty(&mut self) -> DirtyTiles {
        std::mem::take(&mut self.dirty)
    }

    /// Native compositing stays linear float. The document depth controls interchange precision.
    pub fn initialize_bit_depth(&mut self, bits: u16) -> Result<()> {
        if !matches!(bits, 8 | 16 | 32) {
            return Err(Error::InvalidArgument("RGB bit depth"));
        }
        self.bit_depth = bits;
        Ok(())
    }

    pub fn snapshot(&self) -> DocumentSnapshot {
        DocumentSnapshot {
            pool: Arc::clone(&self.pool),
            width: self.width,
            height: self.height,
            dpi: self.dpi,
            bit_depth: self.bit_depth,
            revision: self.revision,
            layers: self.layers.clone(),
            selection: self.selection.clone(),
        }
    }

    /// Idle-only raw-content preview. Clone just this layer's tile references,
    /// never the document's other layers or any pixel buffer.
    pub fn layer_preview(&self, id: LayerId) -> Result<DocumentSnapshot> {
        self.idle()?;
        let mut layer = self.layers[self.layer_index(id)?].clone();
        layer.properties = LayerProperties::default();
        layer.appearance.fill = 1.;
        layer.appearance.blend = crate::BlendMode::Normal;
        layer.clipped = false;
        let range = self.subtree(id)?;
        // Raw content and its mask have independent thumbnails on the same UI row.
        // Group previews still compose descendants, including their masks.
        let mut layers = if layer.group {
            self.layers[range].to_vec()
        } else {
            vec![layer.clone()]
        };
        if layer.mask {
            layer.mask = false;
            layer.white = (self.width, self.height);
            for tile in layer.tiles.values_mut() {
                let pixels = tile
                    .try_pixels()?
                    .iter()
                    .map(|p| {
                        let gray = 1. - p.alpha();
                        let value = if gray <= 0.04045 {
                            gray / 12.92
                        } else {
                            ((gray + 0.055) / 1.055).powf(2.4)
                        };
                        Pixel::from_straight([value, value, value, 1.]).expect("mask preview")
                    })
                    .collect();
                *tile = Arc::new(Tile::from_pixels(pixels)?);
                self.pool.attach(tile)?;
            }
        }
        layer.parent = 0;
        *layers.last_mut().expect("preview root") = layer;
        Ok(DocumentSnapshot {
            selection: crate::Selection::default(),
            pool: Arc::clone(&self.pool),
            width: self.width,
            height: self.height,
            dpi: self.dpi,
            bit_depth: self.bit_depth,
            revision: self.revision,
            layers,
        })
    }

    /// Convenience reference sampler; use try_pixel for fallible storage.
    pub fn pixel(&self, x: u32, y: u32) -> Pixel {
        self.try_pixel(x, y)
            .expect("document read failed; use try_pixel")
    }
    pub fn try_pixel(&self, x: u32, y: u32) -> Result<Pixel> {
        if x >= self.width || y >= self.height {
            return Ok(Pixel::TRANSPARENT);
        }
        composite(&self.layers, x, y)
    }
    pub fn read_row(&self, x: u32, y: u32, count: u32) -> Result<Vec<Pixel>> {
        if y >= self.height || x.checked_add(count).is_none_or(|end| end > self.width) {
            return Err(Error::InvalidArgument("row outside document"));
        }
        composite_row(&self.layers, x, y, count)
    }
    pub fn storage_stats(&self) -> crate::StorageStats {
        self.pool.stats()
    }
    pub fn trim_storage(&self) -> Result<()> {
        self.pool.trim()
    }

    fn idle(&self) -> Result<()> {
        if self.stroke.is_some()
            || self.liquify.is_some()
            || self.transform.is_some()
            || self.adjustment.is_some()
            || self.layer_move.is_some()
        {
            Err(Error::Busy)
        } else {
            Ok(())
        }
    }

    fn layer_index(&self, id: LayerId) -> Result<usize> {
        self.layers
            .iter()
            .position(|l| l.id == id)
            .ok_or(Error::LayerNotFound(id))
    }

    fn bump_revision(&mut self) {
        self.revision = self.revision.saturating_add(1);
    }

    fn dirty_all(&mut self) {
        self.dirty.all = true;
        self.dirty.tiles.clear();
        self.bump_revision();
    }

    fn dirty_tile(&mut self, coord: TileCoord) {
        if !self.dirty.all {
            self.dirty.tiles.insert(coord);
        }
    }

    fn commit(&mut self, command: Command) -> Result<()> {
        let action = command.action();
        self.commit_with_action(command, action)
    }
    fn commit_with_action(&mut self, command: Command, action: crate::HistoryAction) -> Result<()> {
        // Storage follows the command's retained data, never its UI label.
        // Managed results share PagePool identities; unsupported commands and
        // reference tables exceeding the budget retain the encoded fallback.
        let stored =
            StoredCommand::prepare_result_in(&command, self.options.max_history_bytes, &self.pool)?;
        self.history.commit(
            stored.with_action(action),
            self.options.max_history_bytes,
            self.options.max_history_commands,
        );
        Ok(())
    }

    pub fn set_active_layer(&mut self, id: LayerId) -> Result<()> {
        self.idle()?;
        self.layer_index(id)?;
        self.active_layer = id;
        Ok(())
    }

    pub fn add_layer(&mut self, name: impl Into<String>) -> Result<LayerId> {
        self.idle()?;
        let name = name.into();
        if name.is_empty() || name.len() > 1024 || name.contains('\0') {
            return Err(Error::InvalidArgument(
                "layer name must contain 1..=1024 UTF-8 bytes without NUL",
            ));
        }
        if self.layers.len() >= 4096 {
            return Err(Error::ResourceLimit("layer count"));
        }
        let id = self.next_layer_id;
        let next = id.checked_add(1).ok_or(Error::ResourceLimit("layer IDs"))?;
        let mut layer = Layer::new(id, name);
        let index = if self.layers.is_empty() {
            0
        } else {
            let mut selected = self.layer_index(self.active_layer)?;
            if self.layers[selected].mask {
                selected = self.layer_index(self.layers[selected].parent)?;
            }
            let index = if self.layers[selected].group {
                selected
            } else {
                selected + 1
            };
            layer.parent = if self.layers[selected].group {
                self.layers[selected].id
            } else {
                self.layers[selected].parent
            };
            if !self.layers[selected].group {
                layer.clipped = self.layers[selected].clipped
                    || self.layers[index..]
                        .iter()
                        .find(|node| !node.mask && node.parent == layer.parent)
                        .is_some_and(|node| node.clipped);
            }
            index
        };
        self.check_ancestors(layer.parent, crate::LOCK_ALL)?;
        if layer.parent != 0 && self.layer_hierarchy(layer.parent)?.1 >= 16 {
            return Err(Error::ResourceLimit("group nesting exceeds 16"));
        }
        self.commit(Command::AddLayer {
            index,
            layer: layer.clone(),
        })?;
        self.layers.insert(index, layer);
        self.next_layer_id = next;
        self.active_layer = id;
        self.dirty_all();
        Ok(id)
    }

    pub fn remove_layer(&mut self, id: LayerId) -> Result<()> {
        self.idle()?;
        let index = self.layer_index(id)?;
        if self.layers[index].group || self.mask_for(id).is_some() {
            return self.remove_group(id);
        }
        self.check_ancestors(id, crate::LOCK_ALL)?;
        let command = Command::RemoveLayer {
            index,
            layer: self.layers[index].clone(),
        };
        self.commit(command)?;
        self.layers.remove(index);
        self.ensure_active_layer();
        self.dirty_all();
        Ok(())
    }

    pub fn set_layer_properties(&mut self, id: LayerId, after: LayerProperties) -> Result<()> {
        self.idle()?;
        if !after.opacity.is_finite() || !(0.0..=1.0).contains(&after.opacity) {
            return Err(Error::InvalidArgument(
                "layer opacity must be finite in 0..=1",
            ));
        }
        let index = self.layer_index(id)?;
        let before = self.layers[index].properties;
        if after.opacity != before.opacity {
            self.check_ancestors(id, crate::LOCK_ALL)?;
        }
        if before == after {
            return Ok(());
        }
        self.commit(Command::Properties {
            layer: id,
            before,
            after,
        })?;
        self.layers[index].properties = after;
        self.dirty_all();
        Ok(())
    }

    pub fn set_blending(
        &mut self,
        id: LayerId,
        mode: crate::BlendMode,
        opacity: f32,
        fill: f32,
        advanced: [u32; 9],
    ) -> Result<()> {
        self.idle()?;
        self.check_ancestors(id, crate::LOCK_ALL)?;
        let index = self.layer_index(id)?;
        let before = self.layers[index].clone();
        if before.mask
            || (!before.group && mode == crate::BlendMode::PassThrough)
            || !(0.0..=1.0).contains(&opacity)
        {
            return Err(Error::InvalidArgument("invalid blending target"));
        }
        let mut after = before.clone();
        after.properties.opacity = opacity;
        after.appearance.blend = mode;
        after.appearance.fill = fill;
        after.appearance.advanced = advanced;
        after.appearance.validate()?;
        if before.properties == after.properties && before.appearance == after.appearance {
            return Ok(());
        }
        self.commit_with_action(
            Command::LayerEdit {
                selection: None,
                before: vec![before],
                after: vec![after.clone()],
            },
            crate::HistoryAction::LayerProperties,
        )?;
        self.layers[index] = after;
        self.dirty_all();
        Ok(())
    }
    pub fn set_layer_appearance(
        &mut self,
        id: LayerId,
        after: crate::LayerAppearance,
    ) -> Result<()> {
        self.idle()?;
        after.validate()?;
        let index = self.layer_index(id)?;
        if after.blend == crate::BlendMode::PassThrough && !self.layers[index].group {
            return Err(Error::InvalidArgument("pass through requires a group"));
        }
        let before = self.layers[index].appearance;
        self.check_ancestors(self.layers[index].parent, crate::LOCK_ALL)?;
        if self.layers[index].group
            && (after.locks & crate::LOCK_TRANSPARENCY != 0
                || after.offset_x != 0
                || after.offset_y != 0)
        {
            return Err(Error::InvalidArgument(
                "groups have no transparent pixels or local offset",
            ));
        }
        // Unlock/visibility stay usable. All other edits to a fully locked layer fail.
        if before.locks & crate::LOCK_ALL != 0
            && (after.advanced != before.advanced
                || after.fill != before.fill
                || after.blend != before.blend
                || after.dissolve_seed != before.dissolve_seed)
        {
            return Err(Error::LayerLocked);
        }
        if (after.offset_x, after.offset_y) != (before.offset_x, before.offset_y) {
            self.check_ancestors(id, crate::LOCK_POSITION | crate::LOCK_ALL)?;
            before.translated(
                after.offset_x - before.offset_x,
                after.offset_y - before.offset_y,
            )?;
        }
        if before == after {
            return Ok(());
        }
        self.commit(Command::Appearance {
            layer: id,
            before,
            after,
        })?;
        self.layers[index].appearance = after;
        self.dirty_all();
        Ok(())
    }
    pub fn move_layer(&mut self, id: LayerId, dx: i32, dy: i32) -> Result<()> {
        self.move_layers(&[id], dx, dy)
    }
    /// Pick visible content, then optionally translate it in one normal history command.
    /// Empty canvas is a no-op. This runs on the document actor, never the UI thread.
    pub fn pick_layer(&mut self, x: u32, y: u32, dx: i32, dy: i32) -> Result<Option<LayerId>> {
        self.idle()?;
        if x >= self.width || y >= self.height {
            return Ok(None);
        }
        let mut picked = None;
        for (i, layer) in self.layers.iter().enumerate().rev() {
            if layer.group || layer.mask || !groups::visible(&self.layers, layer) {
                continue;
            }
            if self.pick_coverage(i, x, y)? > 0. {
                picked = Some(layer.id);
                break;
            }
        }
        if let Some(id) = picked {
            self.set_active_layer(id)?;
            if (dx != 0 || dy != 0)
                && self
                    .check_ancestors(id, crate::LOCK_POSITION | crate::LOCK_ALL)
                    .is_ok()
            {
                self.move_layer(id, dx, dy)?;
            }
        }
        Ok(picked)
    }
    fn pick_coverage(&self, i: usize, x: u32, y: u32) -> Result<f32> {
        let layer = &self.layers[i];
        let mut alpha = layer.read_canvas_row(x, y, 1)?[0].alpha();
        let mut node = layer;
        loop {
            if let Some(mask) = self.mask_for(node.id).filter(|m| m.properties.visible) {
                alpha *= 1. - mask.read_canvas_row(x, y, 1)?[0].alpha() * mask.properties.opacity;
            }
            if node.parent == 0 || alpha <= 0. {
                break;
            }
            node = self
                .layer(node.parent)
                .ok_or(Error::LayerNotFound(node.parent))?;
        }
        if layer.clipped {
            if let Some((base_i, base)) = self.layers[..i]
                .iter()
                .enumerate()
                .rev()
                .find(|(_, l)| !l.mask && !l.clipped && l.parent == layer.parent)
            {
                if !groups::visible(&self.layers, base) {
                    return Ok(0.);
                }
                alpha *= if base.group {
                    groups::composite_stack(
                        &self.layers[self.subtree(base.id)?],
                        RowSamples::Dense { x, count: 1 },
                        y,
                        base.parent,
                    )?[0].alpha()
                } else {
                    self.pick_coverage(base_i, x, y)?
                };
            } else {
                return Ok(0.);
            }
        }
        Ok(alpha)
    }
    fn ensure_active_layer(&mut self) {
        if self.layer(self.active_layer).is_none() {
            self.active_layer = self.layers.last().map_or(0, |layer| layer.id);
        }
    }

    pub fn begin_stroke(&mut self, brush: Brush, first: InputPoint) -> Result<()> {
        self.begin_brush_stroke(
            BrushDefinition {
                brush,
                ..BrushDefinition::default()
            },
            first,
        )
    }

    pub fn begin_brush_stroke(
        &mut self,
        definition: BrushDefinition,
        first: InputPoint,
    ) -> Result<()> {
        if definition.wet.enabled() {
            return Err(Error::InvalidArgument("use configured wet stroke entry"));
        }
        self.begin_brush_stroke_inner(definition, first, None, None, None)
    }
    /// Explicit Rust execution entry until preset IO and the native bridge support taper.
    pub fn begin_tapered_brush_stroke(
        &mut self,
        definition: BrushDefinition,
        first: InputPoint,
        taper: &crate::StrokeTaper,
    ) -> Result<()> {
        if definition.wet.enabled() {
            return Err(Error::InvalidArgument("use configured wet stroke entry"));
        }
        self.begin_brush_stroke_inner(definition, first, None, Some(taper), None)
    }
    fn begin_brush_stroke_inner(
        &mut self,
        definition: BrushDefinition,
        first: InputPoint,
        mut wet: Option<wet::WetStroke>,
        taper_settings: Option<&crate::StrokeTaper>,
        outline_settings: Option<&crate::StrokeOutline>,
    ) -> Result<()> {
        self.idle()?;
        self.layer_index(self.active_layer)?;
        let outline_settings = outline_settings
            .cloned()
            .unwrap_or_else(|| definition.outline.clone());
        let brush = definition.brush;
        let mut program = if wet.as_ref().is_some_and(|w| w.secondary.is_some()) {
            BrushProgram::compile_wet_pair(definition)?
        } else {
            BrushProgram::compile(definition)?
        };
        program.outline_work = outline_settings.enabled()
            && outline_settings
                .width()
                .effective(brush.radius * 2.)
                .is_ok_and(|w| w > 0.);
        if let Some(wet) = &mut wet {
            self.validate_wet_start(&program, brush, first, wet)?;
        }
        first.validate()?;
        if first.tool == Tool::Mouse && first.capabilities == 0 && first.pressure == 1.
            && wet.is_none() && brush.opacity == 1. && brush.color.alpha() == 1.
            && matches!(brush.mode, BrushMode::Paint | BrushMode::Erase)
        {
            program.specialize_full_pressure_mouse();
        }
        let path_filter = crate::brush_smoothing::PathFilter::new(program.smoothing, first)?;
        Self::validate_stroke_work(
            brush,
            &program,
            1,
            usize::from(program.dual.as_ref().is_some_and(|d| d.step().is_some())),
            wet.as_ref().map_or(0, |w| w.work_per_dab),
        )?;
        let random_serial = if program.write_blend == crate::BlendMode::Dissolve
            || program.scatter.enabled()
            || program.shape_jitter.active()
            || program.transfer_jitter.active()
            || program.color.active()
            || program.dual.as_ref().is_some_and(|d| d.random_active())
        {
            self.random_serial
                .checked_add(1)
                .ok_or(Error::ResourceLimit("random stroke serial exhausted"))?
        } else {
            self.random_serial
        };
        if self
            .layer(self.active_layer)
            .expect("active layer")
            .is_image()
        {
            return Err(Error::InvalidArgument("rasterize image before painting"));
        }
        if self
            .layer(self.active_layer)
            .is_some_and(|l| l.group || l.filter.is_some())
        {
            return Err(Error::InvalidArgument("select a pixel layer to paint"));
        }
        self.check_ancestors(self.active_layer, crate::LOCK_ALL)?;
        if matches!(
            brush.mode,
            BrushMode::Smudge {
                all_layers: true,
                ..
            }
        ) && self.layer(self.active_layer).expect("active").mask
        {
            return Err(Error::InvalidArgument("all-layer smudge sampling on mask"));
        }
        let dual_next = program
            .dual
            .as_ref()
            .and_then(|d| d.step())
            .unwrap_or(f64::INFINITY);
        let initial_shape = program.shape_jitter.sample(random_serial, 0, 0);
        let primary_step = program.step(brush);
        let mut stroke = Stroke {
            gpu_stroke_id: Tile::reserve_id(),
            rgba_scratch: Default::default(),
            layer: self.active_layer,
            brush,
            program,
            last: first,
            path_filter,
            last_dab: first,
            last_carrier: first,
            random_index: 0,
            random_stroke: random_serial,
            random_child: 0,
            dual_next,
            dual_index: 0,
            dual_last: first,
            airbrush_last_ns: first.timestamp_ns,
            paper_cache: None,
            airbrush_tick: false,
            sprayed: false,
            speed: 0.,
            fade_index: 0,
            dual_coverage: BTreeMap::new(),
            stamp_field: BTreeMap::new(),
            wet_primary_field: BTreeMap::new(),
            wet_secondary_field: BTreeMap::new(),
            shape_sample: initial_shape,
            transfer_sample: crate::TransferSample::IDENTITY,
            color_sample: brush.color,
            wet,
            distance_to_next: primary_step,
            direction: None,
            initial_direction: None,
            tip_direction_anchor: first,
            tip_direction: None,
            before: BTreeMap::new(),
            coverage: BTreeMap::new(),
            first_dab: true,
            solid_tiles: Vec::new(),
            coverage_erase: brush.mode == BrushMode::Erase || first.tool == Tool::Eraser,
            coverage_tool_stable: true,
            taper: None,
            outline: outline::OutlineStroke::new(&outline_settings, brush.radius * 2.)?,
            taper_factors: crate::TaperFactors {
                diameter: 1.,
                opacity: 1.,
            },
            path_distance: 0.,
            dab_distance: 0.,
            mask_paint: self
                .layer(self.active_layer)
                .expect("active")
                .mask
                .then(|| Self::mask_tone(brush.color)),
        };
        let captured_taper = taper_settings
            .cloned()
            .unwrap_or_else(|| stroke.program.taper.clone());
        stroke.initialize_taper(Some(&captured_taper))?;
        #[cfg(test)]
        stroke.taper_reference(Some(&captured_taper), self.taper_reference_endpoint)?;
        match self
            .secondary_dab(&mut stroke, first)
            .and_then(|()| self.dab(&mut stroke, first))
            .and_then(|changed| {
                self.render_taper(&mut stroke, false)
                    .map(|tail| changed || tail)
            })
            .and_then(|changed| {
                self.render_stroke_outline(&mut stroke)
                    .map(|outline| changed || outline)
            }) {
            Ok(changed) => {
                if changed {
                    self.bump_revision();
                }
                self.random_serial = random_serial;
                self.stroke = Some(stroke);
                Ok(())
            }
            Err(error) => {
                self.restore_stroke(&stroke);
                Err(error)
            }
        }
    }

    pub fn stroke_to(&mut self, point: InputPoint) -> Result<()> {
        if self.pending_input.is_some() {
            return Err(Error::Busy);
        }
        self.prepare_outline_input();
        if let Some(tail) = self.stroke.as_mut().and_then(|s| s.taper.as_mut()) {
            tail.reset_work();
        }
        let transactional = self
            .stroke
            .as_ref()
            .is_some_and(|s| s.wet.is_some() || s.taper.is_some() || s.outline.is_some());
        let result = self
            .stroke_to_inner(point)
            .and_then(|()| self.publish_outline());
        if result.is_err() && transactional {
            if let Some(stroke) = self.stroke.take() {
                self.restore_stroke(&stroke);
            }
        }
        result
    }

    /// Deposit one stationary airbrush tick. The caller supplies a monotonically
    /// increasing timestamp while the pointer position remains unchanged.
    pub fn airbrush_tick(&mut self, point: InputPoint) -> Result<()> {
        if self.pending_input.is_some() {
            return Err(Error::Busy);
        }
        point.validate()?;
        let current = self.stroke.as_ref().ok_or(Error::NoStroke)?;
        if !current.program.airbrush.enabled() {
            return Err(Error::InvalidArgument("airbrush is not enabled"));
        }
        if current.wet.is_some() || matches!(current.brush.mode, BrushMode::Smudge { .. }) {
            return Err(Error::InvalidArgument(
                "airbrush requires dry paint or erase mode",
            ));
        }
        if (point.x - current.last.x).hypot(point.y - current.last.y) > 1e-9 {
            return Err(Error::InvalidArgument(
                "airbrush tick must remain at the last point",
            ));
        }
        if point.timestamp_ns < current.last.timestamp_ns {
            return Err(Error::InvalidArgument("airbrush time must be monotonic"));
        }
        let interval = current.program.airbrush.interval_ns();
        if point.timestamp_ns.saturating_sub(current.airbrush_last_ns) < interval {
            return Ok(());
        }
        let secondary = current
            .program
            .dual
            .as_ref()
            .is_some_and(|d| d.step().is_some());
        Self::validate_stroke_work(
            current.brush,
            &current.program,
            1,
            usize::from(secondary),
            0,
        )?;
        let mut stroke = self.stroke.take().expect("checked active stroke");
        self.remove_outline_preview(&mut stroke);
        stroke.last = point;
        stroke.airbrush_last_ns = point.timestamp_ns;
        stroke.airbrush_tick = true;
        stroke.sprayed = true;
        stroke.speed = 0.;
        let mut changed = false;
        if secondary {
            if let Err(error) = self.secondary_dab(&mut stroke, point) {
                self.restore_stroke(&stroke);
                return Err(error);
            }
        }
        match self.dab(&mut stroke, point) {
            Ok(value) => changed |= value,
            Err(error) => {
                self.restore_stroke(&stroke);
                return Err(error);
            }
        }
        stroke.last_dab = point;
        match self.render_taper(&mut stroke, false) {
            Ok(value) => changed |= value,
            Err(error) => {
                self.restore_stroke(&stroke);
                return Err(error);
            }
        }
        if changed {
            self.bump_revision();
        }
        stroke.airbrush_tick = false;
        match self.render_stroke_outline(&mut stroke) {
            Ok(value) => {
                if value {
                    self.bump_revision();
                }
            }
            Err(error) => {
                self.restore_stroke(&stroke);
                return Err(error);
            }
        }
        self.stroke = Some(stroke);
        Ok(())
    }
    fn stroke_to_inner(&mut self, point: InputPoint) -> Result<()> {
        let current = self.stroke.as_ref().ok_or(Error::NoStroke)?;
        Self::validate_input_tool(current, point)?;
        let Some(mut filter) = current.path_filter.clone() else {
            return self.stroke_to_direct(point);
        };
        let points = filter.push(point)?;
        Self::validate_filtered_path(current, &points)?;
        self.stroke.as_mut().expect("active stroke").path_filter = Some(filter);
        self.apply_filtered_path(points)
    }

    fn apply_filtered_path(&mut self, points: Vec<InputPoint>) -> Result<()> {
        for point in points {
            if let Err(error) = self.stroke_to_direct(point) {
                if let Some(stroke) = self.stroke.take() {
                    self.restore_stroke(&stroke);
                }
                return Err(error);
            }
        }
        Ok(())
    }

    fn validate_filtered_path(stroke: &Stroke, points: &[InputPoint]) -> Result<()> {
        let mut last = stroke.last;
        let step = stroke.program.step(stroke.brush);
        let secondary_step = stroke.program.dual.as_ref().and_then(|d| d.step());
        let mut next = stroke.distance_to_next;
        let mut secondary_next = stroke.dual_next;
        let mut primary = 0usize;
        let mut secondary = 0usize;
        for &point in points {
            point.validate()?;
            if point.timestamp_ns < last.timestamp_ns {
                return Err(Error::InvalidArgument("filtered time must be monotonic"));
            }
            let distance = (point.x - last.x).hypot(point.y - last.y);
            let count = if distance + 1e-9 < next {
                0
            } else {
                ((distance - next + 1e-9) / step).floor() as usize + 1
            };
            let secondary_count = secondary_step.map_or(0, |s| {
                if distance + 1e-9 < secondary_next {
                    0
                } else {
                    ((distance - secondary_next + 1e-9) / s).floor() as usize + 1
                }
            });
            primary = primary
                .saturating_add(count)
                .saturating_add(usize::from(Self::stationary_primary(stroke, last, point)));
            secondary = secondary
                .saturating_add(secondary_count)
                .saturating_add(usize::from(Self::stationary_secondary(stroke, last, point)));
            next = (next + count as f64 * step - distance).max(step * 1e-9);
            if let Some(s) = secondary_step {
                secondary_next =
                    (secondary_next + secondary_count as f64 * s - distance).max(s * 1e-9);
            }
            last = point;
        }
        Self::validate_stroke_work(
            stroke.brush,
            &stroke.program,
            primary,
            secondary,
            stroke.wet.as_ref().map_or(0, |w| w.work_per_dab),
        )
    }

    fn stroke_to_direct(&mut self, point: InputPoint) -> Result<()> {
        point.validate()?;
        let current = self.stroke.as_ref().ok_or(Error::NoStroke)?;
        if point.timestamp_ns < current.last.timestamp_ns {
            return Err(Error::InvalidArgument("tablet time must be monotonic"));
        }
        let distance = (point.x - current.last.x).hypot(point.y - current.last.y);
        let elapsed_ns = point.timestamp_ns.saturating_sub(current.last.timestamp_ns);
        let speed = if distance > 1e-9 && elapsed_ns > 0 {
            (distance / (elapsed_ns as f64 / 1_000_000_000.)).min(1_000_000.) as f32
        } else {
            0.
        };
        let stationary_pressure = Self::stationary_primary(current, current.last, point);
        let step = current.program.step(current.brush);
        let count = if distance + 1e-9 < current.distance_to_next {
            0
        } else {
            ((distance - current.distance_to_next + 1e-9) / step).floor() as usize + 1
        };
        let dual_step = current.program.dual.as_ref().and_then(|d| d.step());
        let secondary_stationary = Self::stationary_secondary(current, current.last, point);
        let secondary_count = dual_step.map_or(0, |secondary_step| {
            if distance + 1e-9 < current.dual_next {
                0
            } else {
                ((distance - current.dual_next + 1e-9) / secondary_step).floor() as usize + 1
            }
        });
        Self::validate_stroke_work(
            current.brush,
            &current.program,
            count + usize::from(stationary_pressure),
            secondary_count + usize::from(secondary_stationary),
            current.wet.as_ref().map_or(0, |w| w.work_per_dab),
        )?;
        let mut stroke = self.stroke.take().expect("checked active stroke");
        stroke.speed = speed;
        if distance > 1e-9 {
            stroke.direction = Some((point.y - stroke.last.y).atan2(point.x - stroke.last.x));
        }
        let mut position = stroke.distance_to_next;
        let mut secondary_position = stroke.dual_next;
        let mut primary_remaining = count;
        let mut secondary_remaining = secondary_count;
        let mut changed = false;
        while primary_remaining > 0 || secondary_remaining > 0 {
            // Tie goes to the secondary stream; primary reads its current field.
            if secondary_remaining > 0
                && (primary_remaining == 0 || secondary_position <= position + 1e-9)
            {
                let sample = stroke
                    .last
                    .interpolate(point, (secondary_position / distance).min(1.));
                stroke.dab_distance = stroke.path_distance + secondary_position.min(distance);
                if let Err(error) = self.secondary_dab(&mut stroke, sample) {
                    self.restore_stroke(&stroke);
                    return Err(error);
                }
                secondary_position = crate::brush_input_schedule::next_input_position(
                    secondary_position,
                    stroke.path_distance,
                    dual_step.expect("secondary stream"),
                );
                secondary_remaining -= 1;
            } else {
                let sample = stroke
                    .last
                    .interpolate(point, (position / distance).min(1.));
                stroke.dab_distance = stroke.path_distance + position.min(distance);
                match self.dab(&mut stroke, sample) {
                    Ok(dab_changed) => changed |= dab_changed,
                    Err(error) => {
                        self.restore_stroke(&stroke);
                        return Err(error);
                    }
                }
                stroke.last_dab = sample;
                position = crate::brush_input_schedule::next_input_position(
                    position,
                    stroke.path_distance,
                    step,
                );
                primary_remaining -= 1;
            }
        }
        stroke.distance_to_next = (position - distance).max(step * 1e-9);
        if let Some(secondary_step) = dual_step {
            stroke.dual_next = (secondary_position - distance).max(secondary_step * 1e-9);
        }
        stroke.path_distance += distance;
        stroke.dab_distance = stroke.path_distance;
        if secondary_stationary {
            if let Err(error) = self.secondary_dab(&mut stroke, point) {
                self.restore_stroke(&stroke);
                return Err(error);
            }
        }
        if stationary_pressure {
            match self.dab(&mut stroke, point) {
                Ok(dab_changed) => changed |= dab_changed,
                Err(error) => {
                    self.restore_stroke(&stroke);
                    return Err(error);
                }
            }
            stroke.last_dab = point;
        }
        stroke.last = point;
        match self.render_taper(&mut stroke, false) {
            Ok(tail) => changed |= tail,
            Err(error) => {
                self.restore_stroke(&stroke);
                return Err(error);
            }
        }
        if changed {
            self.bump_revision();
        }
        self.stroke = Some(stroke);
        Ok(())
    }

    fn validate_stroke_work(
        brush: Brush,
        program: &BrushProgram,
        count: usize,
        secondary_count: usize,
        wet_work: usize,
    ) -> Result<()> {
        let (primary, secondary) = Self::stroke_input_work(brush, program, wet_work);
        let work = primary
            .repeated(count)
            .combined(secondary.repeated(secondary_count));
        let isolated = count <= 1
            && secondary_count <= 1
            && crate::InputScheduleBudget::default().fits_stamp(work);
        if !isolated
            && (work.dabs > MAX_DABS_PER_SEGMENT || work.visits > MAX_PIXEL_VISITS_PER_SEGMENT)
        {
            return Err(Error::ResourceLimit(
                "input segment too large; resample into shorter segments",
            ));
        }
        Ok(())
    }

    fn stroke_input_work(
        brush: Brush,
        program: &BrushProgram,
        wet_work: usize,
    ) -> (crate::InputScheduleWork, crate::InputScheduleWork) {
        let scatter = program.scatter.maximum_count();
        let diameter = (f64::from(brush.radius)
            * 2.
            * if program.has_mask() {
                std::f64::consts::SQRT_2
            } else {
                1.
            }
            + 2.)
            .ceil() as usize;
        let dual = program.dual.as_ref();
        let paired = dual.filter(|d| d.step().is_none());
        let path = dual.filter(|d| d.step().is_some());
        let sample_cost = match brush.mode {
            // Contiguous row snapshot plus destination pass. Composite
            // sampling still resolves up to four independent source pixels.
            BrushMode::Smudge {
                all_layers: false, ..
            } if wet_work == 0 => 2,
            BrushMode::Smudge { .. } => 5,
            _ => 1,
        } + if program.has_texture() { 8 } else { 0 }
            + if program.write_blend != crate::BlendMode::Normal {
                8
            } else {
                0
            }
            + paired.map_or(0, |d| d.sample_cost())
            + usize::from(path.is_some());
        let primary_colored = dual.filter(|d| d.color.enabled()).map_or(0, |d| {
            (diameter + 1)
                .saturating_pow(2)
                .saturating_mul(d.colored_cost(program.write_blend))
                .saturating_add(if d.step().is_none() {
                    d.colored_work(1, program.write_blend)
                } else {
                    0
                })
        });
        let (secondary_dabs, secondary_visits) = path.map_or((0, 0), |d| d.path_work(1));
        let secondary_colored = path
            .filter(|d| d.color.enabled())
            .map_or(0, |d| d.colored_work(1, program.write_blend));
        let visits = diameter
            .saturating_pow(2)
            .saturating_mul(sample_cost)
            .saturating_add(primary_colored)
            .saturating_add(wet_work)
            .saturating_add(if wet_work > 0 {
                diameter
                    .saturating_pow(2)
                    .saturating_mul(12 + if program.color.active() { 8 } else { 0 })
            } else {
                0
            });
        (
            crate::InputScheduleWork {
                dabs: scatter.saturating_mul(paired.map_or(1, |d| d.maximum_count())),
                visits: visits
                    .saturating_mul(scatter)
                    .saturating_mul(if program.outline_work { 2 } else { 1 }),
            },
            crate::InputScheduleWork {
                dabs: secondary_dabs,
                visits: secondary_visits.saturating_add(secondary_colored),
            },
        )
    }

    pub fn end_stroke(&mut self) -> Result<bool> {
        if self.stroke.as_ref().is_some_and(|s| s.wet.is_some()) {
            return Err(Error::InvalidArgument(
                "use end_wet_brush_stroke for wet strokes",
            ));
        }
        self.finish_stroke().map(|(changed, _)| changed)
    }
    fn finish_stroke(&mut self) -> Result<(bool, Option<crate::WetInk>)> {
        if self.pending_input.is_some() {
            return Err(Error::Busy);
        }
        self.finish_stroke_with_end(true)
    }
    fn finish_stroke_with_end(
        &mut self,
        render_end: bool,
    ) -> Result<(bool, Option<crate::WetInk>)> {
        self.finalize_stroke(render_end, false)
    }
    fn finalize_stroke(&mut self, render_end: bool, coverage_ready: bool) -> Result<(bool, Option<crate::WetInk>)> {
        // The visible filtered endpoint is authoritative. Releasing the pen must not
        // synthesize input, release stabilizer distance, or raise pressure to the raw value.
        let mut stroke = self.stroke.take().ok_or(Error::NoStroke)?;
        self.remove_outline_preview(&mut stroke);
        if render_end {
            if let Some(tail) = &mut stroke.taper {
                tail.reset_work();
            }
            let secondary_final = stroke
                .program
                .dual
                .as_ref()
                .is_some_and(|d| d.step().is_some())
                && (stroke.last.x - stroke.dual_last.x).hypot(stroke.last.y - stroke.dual_last.y)
                    > 1e-7;
            let primary_final =
                (stroke.last.x - stroke.last_dab.x).hypot(stroke.last.y - stroke.last_dab.y) > 1e-7
                    || secondary_final;
            if let Err(error) = Self::validate_stroke_work(
                stroke.brush,
                &stroke.program,
                usize::from(primary_final),
                usize::from(secondary_final),
                stroke.wet.as_ref().map_or(0, |w| w.work_per_dab),
            ) {
                self.restore_stroke(&stroke);
                return Err(error);
            }
            if secondary_final {
                let last = stroke.last;
                if let Err(error) = self.secondary_dab(&mut stroke, last) {
                    self.restore_stroke(&stroke);
                    return Err(error);
                }
            }
            if primary_final {
                let last = stroke.last;
                match self.dab(&mut stroke, last) {
                    Ok(changed) => {
                        if changed {
                            self.bump_revision();
                        }
                    }
                    Err(error) => {
                        self.restore_stroke(&stroke);
                        return Err(error);
                    }
                }
            }
            if let Err(error) = self.render_taper(&mut stroke, true) {
                self.restore_stroke(&stroke);
                return Err(error);
            }
        }
        match self.render_stroke_outline(&mut stroke) {
            Ok(true) => self.bump_revision(),
            Ok(false) => {}
            Err(error) => {
                self.restore_stroke(&stroke);
                return Err(error);
            }
        }
        let index = self.layer_index(stroke.layer)?;
        // Only final surface versions belong to undo. No later dab needs
        // the transient pressure ledger, including the full RGBA wet grid.
        stroke.coverage.clear();
        let mut changes = Vec::new();
        let result = (|| -> Result<()> {
            let ink = stroke.wet.as_ref().and_then(|w| w.carrier.device.as_ref());
            if !coverage_ready {
                self.compute.finish_coverage(stroke.gpu_stroke_id, ink).map_err(crate::Error::Storage)?;
            }
            if let Some(wet) = &mut stroke.wet { wet.carrier.resolve_device()?; }
            for (coord, before) in &stroke.before {
                let layer=&self.layers[index];
                if let Some(tile)=layer.tiles.get(coord) {
                    let extent = (layer.white.0.saturating_sub(coord.x.saturating_mul(64)),
                                  layer.white.1.saturating_sub(coord.y.saturating_mul(64)));
                    let untouched = before.is_none() && tile.unchanged_implicit(extent)?;
                    if untouched || (layer.white==(0,0) && tile.is_empty()) {
                        self.layers[index].tiles.remove(coord);
                    }
                }
                let after = self.layers[index].tiles.get(coord).cloned();
                let equal = match (before, &after) {
                    (None, None) => true,
                    (Some(a), Some(b)) if Arc::ptr_eq(a, b) => true,
                    (Some(a), Some(b)) => match b.matches_stroke_base(stroke.gpu_stroke_id) {
                        Some(equal) => equal,
                        None => b.same_pixels(&a.try_pixels()?)?,
                    },
                    _ => false,
                };
                if equal {
                    // Drop conservative versions that did not change any pixels.
                    if let Some(original) = before {
                        self.layers[index].tiles.insert(*coord, original.clone());
                    }
                } else {
                    changes.push(TileChange {
                        coord: *coord,
                        before: before.clone(),
                        after,
                    });
                }
            }
            self.pool.trim()?;
            Ok(())
        })();
        if let Err(error) = result {
            self.restore_stroke(&stroke);
            return Err(error);
        }
        if changes.is_empty() {
            return Ok((
                false,
                stroke
                    .wet
                    .map(|w| crate::WetInk::new(w.carrier, w.secondary)),
            ));
        }
        let command = Command::Stroke {
            layer: stroke.layer,
            changes,
        };
        let action = match stroke.brush.mode {
            BrushMode::Erase => crate::HistoryAction::Eraser,
            BrushMode::Paint => crate::HistoryAction::Brush,
            BrushMode::Smudge { .. } => crate::HistoryAction::Smudge,
        };
        if let Err(error) = self.commit_with_action(command.clone(), action) {
            // History preparation failed before eviction. Restore all touched
            // tiles, retain the old history, and leave no half-committed stroke.
            self.apply_history(&command, false);
            return Err(error);
        }
        Ok((
            true,
            stroke
                .wet
                .map(|w| crate::WetInk::new(w.carrier, w.secondary)),
        ))
    }

    pub fn cancel_stroke(&mut self) -> Result<()> {
        self.pending_input = None;
        let stroke = self.stroke.take().ok_or(Error::NoStroke)?;
        self.restore_stroke(&stroke);
        Ok(())
    }

    fn restore_stroke(&mut self, stroke: &Stroke) {
        let index = self
            .layer_index(stroke.layer)
            .expect("layers cannot change during strokes");
        for (coord, tile) in &stroke.before {
            Self::restore_tile(&mut self.layers[index], *coord, tile.clone());
            if self.layers[index].appearance.offset_x != 0
                || self.layers[index].appearance.offset_y != 0
            {
                self.dirty.all = true;
                self.dirty.tiles.clear();
            } else {
                self.dirty_tile(*coord);
            }
        }
        if !stroke.before.is_empty() {
            self.bump_revision();
        }
    }

    fn restore_tile(layer: &mut Layer, coord: TileCoord, tile: Option<Arc<Tile>>) {
        if let Some(tile) = tile {
            layer.tiles.insert(coord, tile);
        } else {
            layer.tiles.remove(&coord);
        }
    }

    fn mask_tone(color: Pixel) -> (f32, f32) {
        let c = color.components();
        let a = c[3];
        let encode = |v: f32| {
            if v >= 1. {
                1.
            } else if v <= 0.0031308 {
                v * 12.92
            } else {
                1.055 * v.powf(1. / 2.4) - 0.055
            }
        };
        let gray = if a > 0. {
            encode(c[1] / a)
                + 0.2126 * (encode(c[0] / a) - encode(c[1] / a))
                + 0.0722 * (encode(c[2] / a) - encode(c[1] / a))
        } else {
            1.
        };
        ((1. - gray).clamp(0., 1.), a)
    }
    fn secondary_dab(&mut self, stroke: &mut Stroke, point: InputPoint) -> Result<()> {
        stroke.update_tip_direction(point);
        if stroke.program.tip_dynamics.angle() == crate::AngleControl::InitialDirection
            && stroke.initial_direction.is_none()
        {
            return Ok(());
        }
        if stroke
            .program
            .dual
            .as_ref()
            .is_some_and(|d| d.step().is_some())
            && stroke.queue_taper(point, crate::TaperStream::Secondary)?
        {
            stroke.dual_last = point;
            return Ok(());
        }
        if stroke.program.dual.as_ref().is_some_and(|d| {
            stroke.brush.mode == BrushMode::Paint && d.color.enabled() && d.step().is_some()
        }) && point.tool != Tool::Eraser
        {
            return self.colored_secondary_dab(stroke, point);
        }
        let Some(dual) = stroke.program.dual.as_ref().filter(|d| d.step().is_some()) else {
            return Ok(());
        };
        let next = stroke
            .dual_index
            .checked_add(1)
            .ok_or(Error::ResourceLimit("secondary dab serial exhausted"))?;
        stroke.transfer_sample =
            stroke
                .program
                .transfer_jitter
                .sample(stroke.random_stroke, stroke.dual_index, 0);
        let speed_size = stroke
            .program
            .factor_all(
                stroke.speed,
                point.tangential_pressure,
                stroke.dab_distance as f32,
                point.tilt_magnitude(),
                point.rotation_unit(),
                BrushProgram::direction_unit(stroke.direction),
                stroke.fade_index,
            )
            .0;
        let transfer = stroke.transfer_sample;
        let plan = dual
            .dab(
                point,
                stroke.direction,
                stroke.random_stroke,
                stroke.dual_index,
                0,
                f64::from(
                    stroke.brush.radius
                        * stroke.shape_sample.size
                        * if stroke.program.tip.pressure_size {
                            stroke.program.size_pressure(point.pressure)
                        } else {
                            1.
                        },
                ) * f64::from(speed_size)
                    * f64::from(transfer.size),
                f64::from(speed_size) * f64::from(transfer.size),
            )
            .scaled(stroke.taper_factors.diameter);
        #[cfg(test)]
        let skip_saturated = !self.reference_mix_path;
        #[cfg(not(test))]
        let skip_saturated = true;
        let appearance = self.layers[self.layer_index(stroke.layer)?].appearance;
        let ox = i64::from(appearance.offset_x);
        let oy = i64::from(appearance.offset_y);
        for child in 0..plan.count() {
            let (left, top, right, bottom) = plan.bounds(child);
            let x0 = (left.floor() as i64).clamp(0, i64::from(self.width)) - ox;
            let x1 = (right.ceil() as i64).clamp(0, i64::from(self.width)) - ox;
            let y0 = (top.floor() as i64).clamp(0, i64::from(self.height)) - oy;
            let y1 = (bottom.ceil() as i64).clamp(0, i64::from(self.height)) - oy;
            if x0 >= x1 || y0 >= y1 {
                continue;
            }
            // Rasterize large secondary masks in parallel; keep history and tile
            // publication serial. Stream oversized stamps through the tile loop.
            let area = (x1 - x0) * (y1 - y0);
            if (262144..=8388608).contains(&area) && stroke.taper.is_none() {
                let threads = std::thread::available_parallelism()
                    .map_or(1, usize::from)
                    .min(16);
                let plan = &plan;
                let field = &stroke.dual_coverage;
                let render = |lane: usize| -> Result<Vec<(TileCoord, Vec<Pixel>)>> {
                    let mut result = Vec::new();
                    for ty in
                        (y0.div_euclid(64) + lane as i64..=(y1 - 1).div_euclid(64)).step_by(threads)
                    {
                        for tx in x0.div_euclid(64)..=(x1 - 1).div_euclid(64) {
                            let coord = TileCoord::from_signed(tx as i32, ty as i32);
                            let old = field.get(&coord).map(|t| t.try_pixels()).transpose()?;
                            let mut output = None;
                            for y in y0.max(ty * 64)..y1.min(ty * 64 + 64) {
                                for x in x0.max(tx * 64)..x1.min(tx * 64 + 64) {
                                    let i = ((y - ty * 64) * 64 + x - tx * 64) as usize;
                                    let prev = old.as_ref().map_or(0., |p| p[i].alpha());
                                    if prev == 1. {
                                        continue;
                                    }
                                    let amount = plan.coverage(
                                        child,
                                        (x + ox) as f64 + 0.5,
                                        (y + oy) as f64 + 0.5,
                                    ) * transfer.flow;
                                    let next = prev + amount * (1. - prev);
                                    if next != prev {
                                        let pixels = output.get_or_insert_with(|| {
                                            old.as_ref().map_or_else(
                                                || vec![Pixel::TRANSPARENT; 4096],
                                                |p| p.to_vec(),
                                            )
                                        });
                                        pixels[i] = Pixel::from_straight([0., 0., 0., next])?;
                                    }
                                }
                            }
                            if let Some(values) = output {
                                result.push((coord, values));
                            }
                        }
                    }
                    Ok(result)
                };
                let bands = std::thread::scope(|scope| -> Result<Vec<_>> {
                    let mut handles = Vec::new();
                    for lane in 1..threads {
                        let render = &render;
                        handles.push(
                            std::thread::Builder::new()
                                .spawn_scoped(scope, move || render(lane))
                                .map_err(|_| Error::ResourceLimit("secondary brush worker"))?,
                        );
                    }
                    let mut bands = vec![render(0)?];
                    for h in handles {
                        bands.push(
                            h.join()
                                .map_err(|_| Error::ResourceLimit("secondary brush worker"))??,
                        );
                    }
                    Ok(bands)
                })?;
                for (coord, values) in bands.into_iter().flatten() {
                    if !stroke.dual_coverage.contains_key(&coord)
                        && stroke.dual_coverage.len() >= self.options.max_document_tiles
                    {
                        return Err(Error::ResourceLimit(
                            "secondary coverage tile limit; entire stroke rolled back",
                        ));
                    }
                    let tile = Arc::new(Tile::from_pixels(values)?);
                    self.pool.attach(&tile)?;
                    stroke.dual_coverage.insert(coord, tile);
                    self.pool.trim()?;
                }
                continue;
            }
            for ty in y0.div_euclid(64)..=(y1 - 1).div_euclid(64) {
                for tx in x0.div_euclid(64)..=(x1 - 1).div_euclid(64) {
                    let coord = TileCoord::from_signed(tx as i32, ty as i32);
                    self.capture_taper_tile(
                        stroke.layer,
                        &mut stroke.taper,
                        &stroke.coverage,
                        &stroke.dual_coverage,
                        &stroke.stamp_field,
                        coord,
                    )?;
                    let source = stroke
                        .dual_coverage
                        .get(&coord)
                        .map(|t| t.try_pixels())
                        .transpose()?;
                    let mut updates = Vec::new();
                    for y in y0.max(ty * 64)..y1.min((ty + 1) * 64) {
                        for x in x0.max(tx * 64)..x1.min((tx + 1) * 64) {
                            let offset = (y.rem_euclid(64) * 64 + x.rem_euclid(64)) as usize;
                            let before = source.as_ref().map_or(0., |p| p[offset].alpha());
                            if skip_saturated && before == 1. {
                                continue;
                            }
                            let amount = plan.coverage(
                                child,
                                x as f64 + 0.5 + ox as f64,
                                y as f64 + 0.5 + oy as f64,
                            ) * transfer.flow;
                            if amount == 0. {
                                continue;
                            }
                            let after = before + amount * (1. - before);
                            if after != before {
                                updates.push((offset, Pixel::from_straight([0., 0., 0., after])?));
                            }
                        }
                    }
                    if !updates.is_empty() {
                        if stroke
                            .dual_coverage
                            .get(&coord)
                            .is_some_and(Tile::can_edit_private)
                        {
                            Tile::edit_private(
                                stroke
                                    .dual_coverage
                                    .get_mut(&coord)
                                    .expect("secondary field"),
                                &self.pool,
                                &updates,
                            )?;
                        } else {
                            if !stroke.dual_coverage.contains_key(&coord)
                                && stroke.dual_coverage.len() >= self.options.max_document_tiles
                            {
                                return Err(Error::ResourceLimit(
                                    "secondary coverage tile limit; entire stroke rolled back",
                                ));
                            }
                            let mut values = source
                                .as_ref()
                                .map_or_else(|| vec![Pixel::TRANSPARENT; 4096], |p| p.to_vec());
                            for (offset, value) in updates {
                                values[offset] = value;
                            }
                            let tile = Arc::new(Tile::from_pixels(values)?);
                            self.pool.attach(&tile)?;
                            stroke.dual_coverage.insert(coord, tile);
                        }
                    }
                    drop(source);
                    self.pool.trim()?;
                }
            }
        }
        stroke.dual_index = next;
        stroke.dual_last = point;
        Ok(())
    }
    fn dab(&mut self, stroke: &mut Stroke, point: InputPoint) -> Result<bool> {
        stroke.update_tip_direction(point);
        if stroke.program.tip_dynamics.angle() == crate::AngleControl::InitialDirection
            && stroke.initial_direction.is_none()
        {
            return Ok(false);
        }
        if stroke.queue_taper(point, crate::TaperStream::Primary)? {
            return Ok(false);
        }
        let logical = stroke.random_index;
        let plan = stroke.program.scatter.plan(
            stroke.brush.radius,
            stroke.random_stroke,
            logical,
            stroke.direction,
            point,
            stroke.fade_index,
        );
        if plan.is_some()
            || stroke.program.shape_jitter.active()
            || stroke.program.transfer_jitter.active()
            || stroke.program.color.active()
            || stroke
                .program
                .dual
                .as_ref()
                .is_some_and(|d| d.random_active())
        {
            stroke.random_index = logical
                .checked_add(1)
                .ok_or(Error::ResourceLimit("random dab serial exhausted"))?;
        }
        let result = if let Some(plan) = plan {
            let mut changed = false;
            for index in 0..plan.count {
                let sample = plan.point(index, point);
                if stroke.wet.is_none() {
                    stroke.color_sample = stroke.program.color.sample(
                        stroke.brush.color,
                        stroke.brush.background_color,
                        stroke.random_stroke,
                        logical,
                        index,
                    );
                }
                stroke.shape_sample =
                    stroke
                        .program
                        .shape_jitter
                        .sample(stroke.random_stroke, logical, index);
                stroke.transfer_sample =
                    stroke
                        .program
                        .transfer_jitter
                        .sample(stroke.random_stroke, logical, index);
                if stroke.first_dab {
                    stroke.last_carrier = sample;
                }
                stroke.random_child = index;
                changed |= self.dab_single(stroke, sample)?;
                stroke.last_carrier = sample;
            }
            Ok(changed)
        } else {
            stroke.shape_sample =
                stroke
                    .program
                    .shape_jitter
                    .sample(stroke.random_stroke, logical, 0);
            stroke.transfer_sample =
                stroke
                    .program
                    .transfer_jitter
                    .sample(stroke.random_stroke, logical, 0);
            if stroke.wet.is_none() {
                stroke.color_sample = stroke.program.color.sample(
                    stroke.brush.color,
                    stroke.brush.background_color,
                    stroke.random_stroke,
                    logical,
                    0,
                );
            }
            stroke.random_child = 0;
            stroke.last_carrier = stroke.last_dab;
            self.dab_single(stroke, point)
        };
        if result.is_ok() {
            stroke.fade_index = stroke.fade_index.saturating_add(1);
        }
        result
    }
    fn dab_single(&mut self, stroke: &mut Stroke, point: InputPoint) -> Result<bool> {
        if stroke
            .program
            .dual
            .as_ref()
            .is_some_and(|d| stroke.brush.mode == BrushMode::Paint && d.color.enabled())
            && point.tool != Tool::Eraser
        {
            return self.colored_primary_dab(stroke, point);
        }
        if stroke.program.dual.is_some() {
            self.dab_dispatch::<true>(stroke, point)
        } else {
            self.dab_dispatch::<false>(stroke, point)
        }
    }
    fn dab_dispatch<const DUAL: bool>(
        &mut self,
        stroke: &mut Stroke,
        point: InputPoint,
    ) -> Result<bool> {
        if stroke.wet.is_none() && stroke.mask_paint.is_some() && stroke.program.color.active() {
            stroke.mask_paint = Some(Self::mask_tone(stroke.color_sample));
        }
        // Specialize once per dab: an inactive selection adds no pixel-loop
        // geometry branches or coverage multiplication to the original hot path.
        match (
            self.selection.enabled(),
            stroke.program.has_mask(),
            stroke.program.has_texture(),
        ) {
            (true, true, true) => self.dab_with_selection::<true, true, true, DUAL>(stroke, point),
            (true, false, true) => {
                self.dab_with_selection::<true, false, true, DUAL>(stroke, point)
            }
            (false, true, true) => {
                self.dab_with_selection::<false, true, true, DUAL>(stroke, point)
            }
            (false, false, true) => {
                self.dab_with_selection::<false, false, true, DUAL>(stroke, point)
            }
            (true, true, false) => {
                self.dab_with_selection::<true, true, false, DUAL>(stroke, point)
            }
            (true, false, false) => {
                self.dab_with_selection::<true, false, false, DUAL>(stroke, point)
            }
            (false, true, false) => {
                self.dab_with_selection::<false, true, false, DUAL>(stroke, point)
            }
            (false, false, false) => {
                self.dab_with_selection::<false, false, false, DUAL>(stroke, point)
            }
        }
    }

    // Interior tiles are immutable and share a content ID across the stroke.
    // The ordinary private-edit guard copies them on a subsequent partial edit.
    #[allow(clippy::too_many_arguments)]
    fn write_solid_round_tile(
        &mut self,
        before: &mut BTreeMap<TileCoord, Option<Arc<Tile>>>,
        coverage: &mut BTreeMap<TileCoord, Arc<Tile>>,
        solid_tiles: &mut Vec<(Pixel, Arc<Tile>)>,
        paint: Option<Pixel>,
        index: usize,
        coord: TileCoord,
        position: (i64, i64),
    ) -> Result<Option<bool>> {
        let layer = &self.layers[index];
        let current = layer.tiles.get(&coord);
        let original = before.get(&coord).map_or(current, Option::as_ref);
        let (tx, ty) = position;
        let base = layer.default_pixel(tx * 64, ty * 64);
        let uniform =
            base == layer.default_pixel(tx * 64 + 63, ty * 64 + 63) && !(tx < 0 || ty < 0);
        if paint.is_some_and(|p| p.alpha() != 1.) && (original.is_some() || !uniform) {
            return Ok(None);
        }
        let result = paint.map_or(Pixel::TRANSPARENT, |p| p.over(base));
        let same = if let Some(tile) = current {
            tile.try_pixels()?.iter().all(|p| *p == result)
        } else {
            uniform && base == result
        };
        if !coverage.contains_key(&coord) && coverage.len() >= self.options.max_document_tiles {
            return Err(Error::ResourceLimit(
                "stroke coverage tile limit; entire stroke rolled back",
            ));
        }
        if !same && current.is_none() && self.tile_count() >= self.options.max_document_tiles {
            return Err(Error::ResourceLimit(
                "logical document tile limit; entire stroke rolled back",
            ));
        }
        let mut shared = |pixel: Pixel| -> Result<Arc<Tile>> {
            if let Some((_, tile)) = solid_tiles.iter().find(|(p, _)| *p == pixel) {
                return Ok(tile.clone());
            }
            let tile = Arc::new(Tile::from_pixels(vec![pixel; 4096])?);
            self.pool.attach(&tile)?;
            solid_tiles.push((pixel, tile.clone()));
            Ok(tile)
        };
        coverage.insert(coord, shared(Pixel::from_straight([0., 0., 0., 1.])?)?);
        if !same {
            let tile = shared(result)?;
            before.entry(coord).or_insert_with(|| current.cloned());
            let appearance = layer.appearance;
            self.layers[index].tiles.insert(coord, tile);
            if appearance.offset_x == 0 && appearance.offset_y == 0 {
                self.dirty_tile(coord);
            } else {
                self.dirty.all = true;
                self.dirty.tiles.clear();
            }
        }
        self.pool.trim()?;
        Ok(Some(!same))
    }

    fn dab_with_selection<
        const SELECTED: bool,
        const IMAGED: bool,
        const TEXTURED: bool,
        const DUAL: bool,
    >(
        &mut self,
        stroke: &mut Stroke,
        point: InputPoint,
    ) -> Result<bool> {
        let (speed_size, speed_flow, speed_opacity) = stroke.program.factor_all(
            stroke.speed,
            point.tangential_pressure,
            stroke.dab_distance as f32,
            point.tilt_magnitude(),
            point.rotation_unit(),
            BrushProgram::direction_unit(stroke.direction),
            stroke.fade_index,
        );
        let transfer = stroke.transfer_sample;
        let opacity_factor = speed_opacity * transfer.opacity;
        let base_radius = f64::from(
            stroke.brush.radius
                * stroke.shape_sample.size
                * transfer.size
                * if stroke.program.tip.pressure_size {
                    stroke.program.size_pressure(point.pressure)
                } else {
                    1.
                },
        ) * f64::from(speed_size);
        let radius = base_radius * f64::from(stroke.taper_factors.diameter);
        let pressure_opacity = stroke
            .program
            .opacity_pressure(point.pressure)
            .map(|p| p * stroke.taper_factors.opacity * opacity_factor)
            .or_else(|| {
                (stroke.taper.is_some() || opacity_factor != 1.)
                    .then_some(stroke.taper_factors.opacity * opacity_factor)
            });
        let paper_texture = TEXTURED
            && stroke
                .program
                .texture
                .as_ref()
                .is_some_and(|t| t.document_space());
        let write_blend = stroke.program.write_blend;
        let capped = (stroke.wet.is_some()
            || stroke.brush.opacity < 1.
            || pressure_opacity.is_some()
            || paper_texture
            || write_blend != crate::BlendMode::Normal)
            && !matches!(stroke.brush.mode, BrushMode::Smudge { .. });
        let flow = if capped { 1. } else { stroke.brush.opacity }
            * stroke.program.tip.flow
            * match stroke.brush.mode {
                BrushMode::Smudge {
                    pressure_strength, ..
                } => {
                    if pressure_strength {
                        stroke.program.flow_pressure(point.pressure)
                    } else {
                        1.
                    }
                }
                _ => {
                    if stroke.program.tip.pressure_flow {
                        stroke.program.flow_pressure(point.pressure)
                    } else {
                        1.
                    }
                }
            }
            * if matches!(stroke.brush.mode, BrushMode::Smudge { .. }) {
                stroke.taper_factors.opacity
            } else {
                1.
            }
            * speed_flow
            * transfer.flow;
        if radius == 0. {
            if let Some(wet) = &mut stroke.wet {
                wet.carrier.reset_path()?;
            }
            return Ok(false);
        }
        if stroke.wet.is_none() && (flow == 0. || stroke.brush.opacity == 0.) {
            return Ok(false);
        }
        let geometry = stroke.program.dab_geometry(
            point,
            if stroke.program.tip_dynamics.angle() == crate::AngleControl::InitialDirection {
                stroke.initial_direction
            } else {
                stroke.tip_direction
            },
            stroke.shape_sample,
        );
        let texture_dab = if TEXTURED {
            stroke.program.texture_dab(point, geometry)
        } else {
            None
        };
        let dual_path = DUAL
            && stroke
                .program
                .dual
                .as_ref()
                .is_some_and(|d| d.step().is_some());
        let dual_dab = if DUAL && !dual_path {
            Some(
                stroke
                    .program
                    .dual
                    .as_ref()
                    .expect("compiled dual")
                    .dab(
                        point,
                        stroke.direction,
                        stroke.random_stroke,
                        stroke.random_index.saturating_sub(1),
                        stroke.random_child,
                        base_radius,
                        f64::from(speed_size),
                    )
                    .scaled(stroke.taper_factors.diameter),
            )
        } else {
            None
        };
        let (extent_x, extent_y) = stroke.program.extent(radius, geometry);
        let mut left = point.x - extent_x - 1.0;
        let mut top = point.y - extent_y - 1.0;
        let mut right = point.x + extent_x + 1.0;
        let mut bottom = point.y + extent_y + 1.0;
        if stroke.first_dab
            && matches!(
                stroke.brush.mode,
                BrushMode::Smudge {
                    finger_painting: true,
                    ..
                }
            )
        {
            if let Some(plan) = &dual_dab {
                for child in 0..plan.count() {
                    let (l, t, r, b) = plan.bounds(child);
                    left = left.min(l);
                    top = top.min(t);
                    right = right.max(r);
                    bottom = bottom.max(b);
                }
            }
        }
        let x0 = (left.floor() as i64).clamp(0, i64::from(self.width));
        let y0 = (top.floor() as i64).clamp(0, i64::from(self.height));
        let x1 = (right.ceil() as i64).clamp(0, i64::from(self.width));
        let y1 = (bottom.ceil() as i64).clamp(0, i64::from(self.height));
        let index = self.layer_index(stroke.layer)?;
        let appearance = self.layers[index].appearance;
        let mask = self.layers[index].mask;
        let alpha_locked = !mask && appearance.locks & crate::LOCK_TRANSPARENCY != 0;
        let requested_erase = stroke.brush.mode == BrushMode::Erase
            || (point.tool == Tool::Eraser
                && !matches!(stroke.brush.mode, BrushMode::Smudge { .. }));
        // A clipped paint layer uses the secondary pigment. Keep the tool
        // identity intact for stroke history and leave mask editing unchanged.
        let replace = requested_erase && !mask && self.layers[index].clipped;
        let erase = requested_erase && !replace;
        stroke.coverage_tool_stable &= erase == stroke.coverage_erase;
        let dab_color = if replace { stroke.brush.background_color } else { stroke.color_sample };
        let mut changed = false;
        let mask_dab = if IMAGED {
            stroke.program.mask_dab_with_geometry(radius, geometry)
        } else {
            None
        };
        if stroke.outline.is_some() && !erase && pressure_opacity != Some(0.) {
            let updates =
                self.outline_shape(stroke, (left, top, right, bottom), point, radius, |x, y| {
                    let mut coverage = if let Some(mask) = &mask_dab {
                        mask.coverage(x - point.x, y - point.y)
                    } else {
                        stroke.program.procedural_coverage_with_geometry(
                            x - point.x,
                            y - point.y,
                            radius,
                            geometry,
                        )
                    };
                    if DUAL {
                        coverage = if dual_path {
                            stroke.program.dual.as_ref().expect("dual").combine(
                                coverage,
                                Self::wet_secondary_coverage(stroke, x, y, appearance)?,
                            )
                        } else {
                            dual_dab.as_ref().expect("dual").combine(coverage, x, y)
                        };
                    }
                    if TEXTURED {
                        let texture = texture_dab.as_ref().expect("texture");
                        coverage = if paper_texture {
                            coverage * texture.coverage(x, y)
                        } else {
                            texture.apply(coverage, x, y)
                        };
                    }
                    Ok(coverage)
                })?;
            outline::install_shape(
                &mut stroke.outline,
                &mut stroke.taper,
                updates,
                self.options.max_document_tiles,
            )?;
        }
        if stroke.wet.is_none() && (x0 >= x1 || y0 >= y1) {
            return Ok(false);
        }
        // Direct blending computes falloff in its shader. Only request a
        // standalone raster for consumers that need the tip on the host.
        let stamp_image = mask_dab
            .as_ref()
            .and_then(|m| m.raster_image())
            .filter(|(_, _, bytes)| bytes.len() <= 4096 * 4096);
        let finger = stroke.first_dab
            && matches!(
                stroke.brush.mode,
                BrushMode::Smudge {
                    finger_painting: true,
                    ..
                }
            );
        let simple_smear = matches!(
            stroke.brush.mode,
            BrushMode::Smudge {
                all_layers: false,
                ..
            }
        ) || finger;
        let burn = texture_dab
            .as_ref()
            .filter(|_| !paper_texture)
            .and_then(|t| t.native_burn());
        let paired = if simple_smear
            && !(finger
                && stroke
                    .program
                    .dual
                    .as_ref()
                    .is_some_and(|d| d.color.enabled()))
        {
            dual_dab.as_ref().and_then(|d| d.paired_tip())
        } else {
            None
        };
        let darken = dual_path && stroke.program.dual.as_ref().is_some_and(|d| d.is_darken());
        let gpu_tip = (|| {
            if radius < 128. || x1 <= x0 || y1 <= y0 {
                return None;
            }
            let (rotation, aspect) = geometry.raster_axes();
            if (simple_smear
                || (!SELECTED
                    && !alpha_locked
                    && !matches!(stroke.brush.mode, BrushMode::Smudge { .. })))
                && ((!IMAGED && aspect == 1.) || stamp_image.is_some())
                && (!DUAL || darken || paired.is_some())
                && !mask
                && self.compute.stamp_supported()
                // The wet shader already evaluates the tip. Preparing a separate
                // CPU raster here would map a full mask on each cache miss.
                && (stroke.wet.is_none() || (!DUAL && !SELECTED && !alpha_locked
                    && !stroke.airbrush_tick && !erase && burn.is_none()
                    && stroke.wet.as_ref().is_some_and(|w| !w.all_layers)))
                && (!TEXTURED || paper_texture || burn.is_some())
                && stroke.taper.is_none()
                && stroke.outline.is_none()
                && write_blend == crate::BlendMode::Normal
                && !stroke.program.color.active()
                && appearance.offset_x == 0
                && appearance.offset_y == 0
            {
                return None;
            }
            let (profile, image, bytes) = if let Some(m) = &mask_dab {
                m.raster_image()?
            } else {
                let (core, width) = stroke.program.procedural_shape(radius);
                // The solid-tile writer is cheaper for a hard round tip.
                if width == 0. && aspect == 1. && !TEXTURED && !DUAL {
                    return None;
                }
                ([core as f32, width as f32], [0, 0], &[][..])
            };
            // Normalize a soft round tip across pressure changes. One
            // quadrant covers even the extended tip-space texture envelope.
            let round = !IMAGED && aspect == 1.;
            // Erasing is bandwidth bound. For integer-aligned fixed tips a
            // directly indexed quadrant replaces four interpolated reads.
            let direct = erase
                && round
                && !stroke.program.tip.pressure_size
                && point.x.fract() == 0.
                && point.y.fract() == 0.
                && extent_x.max(extent_y) <= 2046.;
            let normalized = !direct && round && profile[0] == 0. && profile[1] > 0.;
            let scale = if normalized {
                256. / f64::from(profile[1])
            } else {
                1.
            };
            let profile = if normalized { [0., 256.] } else { profile };
            let (hx, hy) = (extent_x.ceil() as i64 + 2, extent_y.ceil() as i64 + 2);
            let whole = 4 * hx * hy <= 2 * (x1 - x0) * (y1 - y0);
            let (left, top) = if whole {
                (point.x.floor() as i64 - hx, point.y.floor() as i64 - hy)
            } else {
                (x0, y0)
            };
            let (size, origin) = if direct {
                ([hx as u32, hy as u32], [0.5, 0.5])
            } else if normalized {
                ([1088, 1088], [0., 0.])
            } else {
                let size = if whole {
                    [(2 * hx) as u32, (2 * hy) as u32]
                } else {
                    [(x1 - x0) as u32, (y1 - y0) as u32]
                };
                (
                    size,
                    [
                        (left as f64 + 0.5 - point.x) as f32,
                        (top as f64 + 0.5 - point.y) as f32,
                    ],
                )
            };
            let rotation = if !IMAGED && aspect == 1. {
                [1., 0.]
            } else {
                rotation
            };
            let grid = paint_ops::TipGrid {
                size,
                origin,
                rotation,
                profile,
                aspect,
                image,
            };
            let raster = self.compute.raster_tip(grid, bytes)?;
            if raster.len() != size[0] as usize * size[1] as usize {
                return None;
            }
            Some(move |x: f64, y: f64| {
                if direct {
                    return raster[(y - point.y).abs() as usize * size[0] as usize
                        + (x - point.x).abs() as usize];
                }
                if normalized {
                    let u = (x - point.x).abs() * scale;
                    let v = (y - point.y).abs() * scale;
                    let stride = size[0] as usize;
                    if u >= f64::from(size[0] - 1) || v >= f64::from(size[1] - 1) {
                        return round_coverage(x - point.x, y - point.y, (0., 256. / scale));
                    }
                    let i = v as usize * stride + u as usize;
                    let (a, b) = (
                        (u - u as usize as f64) as f32,
                        (v - v as usize as f64) as f32,
                    );
                    let s = raster[i] + (raster[i + 1] - raster[i]) * a;
                    let t = raster[i + stride] + (raster[i + stride + 1] - raster[i + stride]) * a;
                    return s + (t - s) * b;
                }
                let (ix, iy) = ((x as i64 - left) as usize, (y as i64 - top) as usize);
                raster[iy * size[0] as usize + ix]
            })
        })();
        let mut wet = self.prepare_wet(stroke, point, radius, geometry, |x, y| {
            let mut coverage = if let Some(mask) = &mask_dab {
                mask.coverage(x - point.x, y - point.y)
            } else {
                stroke.program.procedural_coverage_with_geometry(
                    x - point.x,
                    y - point.y,
                    radius,
                    geometry,
                )
            };
            if DUAL {
                coverage = if dual_path {
                    stroke.program.dual.as_ref().expect("dual").combine(
                        coverage,
                        Self::wet_secondary_coverage(stroke, x, y, appearance)?,
                    )
                } else {
                    dual_dab.as_ref().expect("dual").combine(coverage, x, y)
                };
            }
            if TEXTURED && !paper_texture {
                coverage = texture_dab.as_ref().expect("texture").apply(coverage, x, y);
            }
            Ok(coverage)
        })?;
        if x0 >= x1 || y0 >= y1 || (wet.is_some() && (flow == 0. || stroke.brush.opacity == 0.)) {
            Self::commit_wet(stroke, wet)?;
            return Ok(false);
        }
        if stroke.wet.is_none()
            && matches!(stroke.brush.mode, BrushMode::Smudge { .. })
            && !(stroke.first_dab
                && matches!(
                    stroke.brush.mode,
                    BrushMode::Smudge {
                        finger_painting: true,
                        ..
                    }
                ))
            && (point.x - stroke.last_carrier.x).hypot(point.y - stroke.last_carrier.y) < 1e-9
        {
            stroke.first_dab = false;
            return Ok(false);
        }
        #[cfg(test)]
        let skip_saturated = !self.reference_mix_path;
        #[cfg(not(test))]
        let skip_saturated = true;
        let airbrush_tick = stroke.airbrush_tick;
        let color_capped = capped && stroke.program.color.active() && !erase && !airbrush_tick;
        let wet_color = (stroke.wet.is_some() && stroke.program.color.active()).then(|| {
            stroke.program.color.prepare(
                stroke.brush.background_color,
                stroke.random_stroke,
                stroke.random_index.saturating_sub(1),
                stroke.random_child,
            )
        });
        let wet_smudge = wet.is_some() && matches!(stroke.brush.mode, BrushMode::Smudge { .. });
        // A page of workers reads one immutable dab plan. The same shape
        // evaluator handles image tips, secondary tips and periodic spray.
        #[cfg(test)]
        let tiled = !self.reference_round_path && skip_saturated;
        #[cfg(not(test))]
        let tiled = true;
        let circular = (!IMAGED)
            .then(|| stroke.program.round_profile(radius, geometry))
            .flatten();
        let custom = IMAGED || DUAL || circular.is_none();
        let smear = matches!(stroke.brush.mode, BrushMode::Smudge { .. });
        // Pickup is ordered between dabs. Once sampled, the ink grid and
        // geometry are immutable, so tile workers can share the same dab.
        let parallel_wet = wet.is_some() && !SELECTED && !alpha_locked && !airbrush_tick
            && !DUAL && radius >= 128. && write_blend == crate::BlendMode::Normal
            && self.compute.stamp_supported();
        if tiled
            && (simple_smear || (!SELECTED && !alpha_locked))
            && !mask
            && (stroke.wet.is_none() || parallel_wet)
            && stroke.taper.is_none()
            && stroke.outline.is_none()
            && appearance.offset_x == 0
            && appearance.offset_y == 0
            && (parallel_wet || if smear {
                simple_smear && (radius >= 64. || self.compute.stamp_supported())
            } else {
                radius >= 128.
                    && !color_capped
                    && write_blend == crate::BlendMode::Normal
                    && (custom || TEXTURED || airbrush_tick
                        || circular.is_some_and(|(core, width)| core == 0. || width >= 128.))
            })
        {
            // Pin only intersecting secondary tiles. For oversized plans keep
            // streaming individual tiles through the paged compositor below.
            let stride = (x1 - 1) / 64 - x0 / 64 + 1;
            let rows = (y1 - 1) / 64 - y0 / 64 + 1;
            if !dual_path || (stride * rows) as usize <= self.options.max_resident_tiles / 2 {
                let mut secondary = Vec::new();
                if dual_path {
                    for ty in y0 / 64..=(y1 - 1) / 64 {
                        for tx in x0 / 64..=(x1 - 1) / 64 {
                            let coord = TileCoord::from_signed(tx as i32, ty as i32);
                            secondary.push(
                                stroke
                                    .dual_coverage
                                    .get(&coord)
                                    .map(|t| t.try_pixels())
                                    .transpose()?,
                            );
                        }
                    }
                }
                let profile = circular.unwrap_or((0., f64::INFINITY));
                // Only depth varies between stamps in a document-anchored pattern.
                if (paper_texture || burn.is_some()) && stroke.paper_cache.is_none() {
                    stroke.paper_cache = stroke.program.texture.as_ref()
                        .zip(texture_dab.as_ref()).and_then(|(t, dab)| t.repeat(dab));
                }
                let repeat = if paper_texture {
                    stroke.paper_cache.as_ref()
                } else {
                    None
                };
                let shape = |x: f64, y: f64| {
                    let mut value = if let Some(sample) = &gpu_tip {
                        sample(x, y)
                    } else if let Some(m) = &mask_dab {
                        m.coverage(x - point.x, y - point.y)
                    } else if circular.is_none() {
                        stroke.program.procedural_coverage_with_geometry(
                            x - point.x,
                            y - point.y,
                            radius,
                            geometry,
                        )
                    } else {
                        round_coverage(x - point.x, y - point.y, profile)
                    };
                    if let Some(d) = &dual_dab {
                        value = d.combine(value, x, y);
                    } else if dual_path {
                        let (ix, iy) = (x as i64, y as i64);
                        let k = ((iy / 64 - y0 / 64) * stride + ix / 64 - x0 / 64) as usize;
                        let b = secondary[k]
                            .as_ref()
                            .map_or(0., |p| p[((iy % 64) * 64 + ix % 64) as usize].alpha());
                        value = stroke
                            .program
                            .dual
                            .as_ref()
                            .expect("dual")
                            .combine(value, b);
                    }
                    match &texture_dab {
                        Some(t) if paper_texture => (
                            value,
                            repeat.map_or_else(
                                || t.coverage(x, y),
                                |([w, h], pixels)| {
                                    let wrap = |v: usize, n: usize| {
                                        if n.is_power_of_two() {
                                            v & (n - 1)
                                        } else {
                                            v % n
                                        }
                                    };
                                    let grain = pixels[wrap(y as usize, *h as usize) * *w as usize
                                        + wrap(x as usize, *w as usize)];
                                    1. - t.paper_depth() * (1. - grain)
                                },
                            ),
                        ),
                        Some(t) => (t.apply(value, x, y), 1.),
                        None => (value, 1.),
                    }
                };
                let pressure = pressure_opacity.unwrap_or(1.);
                let secondary_alpha = |tx: u32, ty: u32, dst: &mut [f32]| {
                    let idx = ((ty as i64 - y0 / 64) * stride + tx as i64 - x0 / 64) as usize;
                    if let Some(Some(pixels)) = secondary.get(idx) {
                        for (a, p) in dst.iter_mut().zip(pixels.iter()) {
                            *a = p.alpha();
                        }
                    }
                };
                let device_stamp = ((!DUAL || darken || paired.is_some())
                    && (stamp_image.is_some() || circular.is_some())
                    && (!TEXTURED || repeat.is_some() || burn.is_some())
                    && self.compute.stamp_supported())
                .then(|| {
                    let (period, paper) = stroke
                        .paper_cache
                        .as_ref()
                        .map_or(([0, 0], None), |(dims, v)| (*dims, Some(v)));
                    paint_ops::Stamp {
                        stroke_id: stroke.gpu_stroke_id,
                        paired,
                        darken: if darken { Some(&secondary_alpha) } else { None },
                        tip_burn: burn.map(|v| v.1),
                        selection: &[],
                        white: [self.layers[index].white.0, self.layers[index].white.1],
                        lock_alpha: alpha_locked,
                        finger,
                        smudge: smear.then_some((
                            [self.width, self.height],
                            [
                                point.x - stroke.last_carrier.x,
                                point.y - stroke.last_carrier.y,
                            ],
                        )),
                        bounds: [x0 as u32, y0 as u32, x1 as u32, y1 as u32],
                        center: [point.x as f32, point.y as f32],
                        profile: stamp_image.map_or([profile.0 as f32, profile.1 as f32], |v| v.0),
                        image: stamp_image.map_or([0, 0], |v| v.1),
                        mask: mask_dab.as_ref().map(|m| m.image_owner()),
                        rotation: geometry.raster_axes().0,
                        paper_depth: texture_dab.as_ref().map_or(1., |t| t.paper_depth()),
                        color: dab_color.components(),
                        flow: if airbrush_tick {
                            flow * stroke.brush.opacity * pressure
                        } else {
                            flow
                        },
                        erase,
                        compact: false,
                        defer_coverage: false,
                        cap: (!smear && capped && !airbrush_tick)
                            .then_some((pressure, stroke.brush.opacity)),
                        period,
                        paper,
                    }
                });
                if let Some(dab) = wet.as_mut() {
                    if let Some(mut plan) = device_stamp.filter(|_| wet_color.is_none() &&
                        !stroke.wet.as_ref().is_some_and(|w|w.all_layers)) {
                        plan.cap = (!wet_smudge).then_some((pressure, stroke.brush.opacity));
                        plan.smudge = None;
                        if let Some(changed) = self.paint_wet_tiles(&mut stroke.before, &mut stroke.coverage,
                            index, &plan, dab, radius, geometry.raster_axes().1)? {
                            stroke.first_dab = false;
                            Self::commit_wet(stroke, wet)?;
                            return Ok(changed);
                        }
                    }
                    dab.resolve_output()?;
                    let sample = |x: f64, y: f64| {
                        let (u, v) = geometry.normalized(x - point.x, y - point.y, radius);
                        let ink = dab.sample(u.clamp(0., 1.), v.clamp(0., 1.));
                        wet_color.map_or(ink, |transform| transform.apply(ink))
                    };
                    let changed = self.paint_round_tiles(
                        &mut stroke.rgba_scratch,
                        &mut stroke.before, &mut stroke.coverage, index, (x0, y0, x1, y1),
                        dab_color, erase, false, flow,
                        (!wet_smudge).then_some((pressure, stroke.brush.opacity)),
                        None, false, Some(&sample), None, shape,
                    )?;
                    stroke.first_dab = false;
                    Self::commit_wet(stroke, wet)?;
                    return Ok(changed);
                }
                if smear {
                    if let Some(changed) = self.smudge_round_tiles(
                        &mut stroke.before,
                        index,
                        point,
                        (
                            point.x - stroke.last_carrier.x,
                            point.y - stroke.last_carrier.y,
                        ),
                        flow,
                        profile,
                        (x0, y0, x1, y1),
                        TEXTURED || custom,
                        device_stamp,
                        SELECTED,
                        alpha_locked,
                        finger,
                        |x, y, _| {
                            let (value, paper) = shape(x, y);
                            value * flow * paper
                        },
                    )? {
                        stroke.first_dab = false;
                        return Ok(changed);
                    }
                } else {
                    stroke.first_dab = false;
                    return self.paint_round_tiles(
                        &mut stroke.rgba_scratch,
                        &mut stroke.before,
                        &mut stroke.coverage,
                        index,
                        (x0, y0, x1, y1),
                        dab_color,
                        erase,
                        erase && stroke.brush.mode == BrushMode::Erase,
                        flow,
                        (capped && !airbrush_tick).then_some((pressure, stroke.brush.opacity)),
                        airbrush_tick.then_some((stroke.brush.opacity, pressure)),
                        // Motion uses a stable erase plane until the first timed
                        // spray changes the surface outside the pressure ledger.
                        !stroke.program.airbrush.enabled() || (erase && !stroke.sprayed),
                        None,
                        device_stamp,
                        shape,
                    );
                }
            }
        }
        if let Some(dab) = wet.as_mut() { dab.resolve_output()?; }
        let smudge = if wet_smudge {
            None
        } else {
            self.prepare_smudge(stroke, point, x0, y0, x1, y1)?
        };
        let opaque_repeat = skip_saturated
            && !capped
            && stroke.wet.is_none()
            && !stroke
                .program
                .dual
                .as_ref()
                .is_some_and(|d| d.color.enabled())
            && smudge.is_none()
            && !mask
            && !alpha_locked
            && write_blend == crate::BlendMode::Normal
            && stroke.brush.opacity >= 1.
            && flow >= 1.
            && (erase || dab_color.alpha() >= 1.)
            && !stroke.program.color.active()
            && stroke.taper.is_none();
        stroke.first_dab = false;
        let (x0, x1) = (
            x0 - i64::from(appearance.offset_x),
            x1 - i64::from(appearance.offset_x),
        );
        let (y0, y1) = (
            y0 - i64::from(appearance.offset_y),
            y1 - i64::from(appearance.offset_y),
        );
        let (px, py) = (
            point.x - f64::from(appearance.offset_x),
            point.y - f64::from(appearance.offset_y),
        );
        let round = if !IMAGED
            && !DUAL
            && radius >= 64.
            && stroke.wet.is_none()
            && stroke.taper.is_none()
            && stroke.outline.is_none()
            && !stroke.program.airbrush.enabled()
        {
            stroke.program.round_profile(radius, geometry)
        } else {
            None
        };
        #[cfg(test)]
        let round = if self.reference_round_path {
            None
        } else {
            round
        };
        // Tip textures can add coverage outside the round silhouette.
        let round = round.filter(|_| !TEXTURED);
        let solid = skip_saturated
            && round.is_some()
            && smudge.is_none()
            && !mask
            && !alpha_locked
            && (!erase || stroke.brush.opacity == 1.)
            && stroke.coverage_tool_stable
            && !stroke.program.color.active()
            && write_blend == crate::BlendMode::Normal
            && flow == 1.
            && pressure_opacity.unwrap_or(1.) == 1.
            && (opaque_repeat || capped);
        for ty in y0.div_euclid(64)..=(y1 - 1).div_euclid(64) {
            for tx in x0.div_euclid(64)..=(x1 - 1).div_euclid(64) {
                let coord = TileCoord::from_signed(tx as i32, ty as i32);
                use crate::selection::TileCoverage;
                let mut selection_tile = None;
                if let Some((core, width)) = round {
                    let dx = (tx as f64 * 64. + 32. - px).abs();
                    let dy = (ty as f64 * 64. + 32. - py).abs();
                    if (dx - 31.5).max(0.).hypot((dy - 31.5).max(0.))
                        > core + 8. * width.max(0.25) + 1e-7
                    {
                        continue;
                    }
                    if SELECTED {
                        let tile = self.selection_cache.tile(
                            &self.selection,
                            tx * 64 + i64::from(appearance.offset_x),
                            ty * 64 + i64::from(appearance.offset_y),
                        );
                        if matches!(tile, TileCoverage::Empty) {
                            continue;
                        }
                        selection_tile = Some(tile);
                    }
                    if solid && !matches!(selection_tile, Some(TileCoverage::Partial(_))) {
                        // A shared full-coverage tile is also a constant-time
                        // saturation test for later, partially overlapping dabs.
                        if stroke.coverage.get(&coord).is_some_and(|tile| {
                            stroke
                                .solid_tiles
                                .iter()
                                .any(|(p, t)| p.alpha() == 1. && Arc::ptr_eq(t, tile))
                        }) {
                            continue;
                        }
                        if tx * 64 >= x0
                            && (tx + 1) * 64 <= x1
                            && ty * 64 >= y0
                            && (ty + 1) * 64 <= y1
                            && (dx + 31.5).hypot(dy + 31.5) < core - 1e-7
                        {
                            if let Some(written) = self.write_solid_round_tile(
                                &mut stroke.before,
                                &mut stroke.coverage,
                                &mut stroke.solid_tiles,
                                (!erase).then(|| dab_color.scaled(stroke.brush.opacity)),
                                index,
                                coord,
                                (tx, ty),
                            )? {
                                changed |= written;
                                continue;
                            }
                        }
                    }
                }
                self.capture_taper_tile(
                    stroke.layer,
                    &mut stroke.taper,
                    &stroke.coverage,
                    &stroke.dual_coverage,
                    &stroke.stamp_field,
                    coord,
                )?;
                let source = self.layers[index]
                    .tiles
                    .get(&coord)
                    .map(|t| t.try_pixels())
                    .transpose()?;
                if alpha_locked
                    && (erase || (source.is_none() && self.layers[index].white == (0, 0)))
                {
                    continue;
                }
                let private = stroke.before.contains_key(&coord)
                    && self.layers[index]
                        .tiles
                        .get(&coord)
                        .is_some_and(Tile::can_edit_private);
                let mut updates = Vec::new();
                let mut pixels: Option<Vec<Pixel>> = None;
                let original = if capped {
                    stroke
                        .before
                        .get(&coord)
                        .and_then(Option::as_ref)
                        .map(|t| t.try_pixels())
                        .transpose()?
                } else {
                    None
                };
                let prior_coverage = stroke
                    .coverage
                    .get(&coord)
                    .map(|t| t.try_pixels())
                    .transpose()?;
                let secondary_coverage = if dual_path {
                    stroke
                        .dual_coverage
                        .get(&coord)
                        .map(|t| t.try_pixels())
                        .transpose()?
                } else {
                    None
                };
                let mut coverage_updates = Vec::new();
                for y in y0.max(ty * 64)..y1.min((ty + 1) * 64) {
                    let start_x = x0.max(tx * 64);
                    let end_x = x1.min((tx + 1) * 64);
                    let selection_row = if let Some(TileCoverage::Partial(values)) = &selection_tile
                    {
                        let offset = ((y - ty * 64) * 64 + start_x - tx * 64) as usize;
                        let mut row = [0.; 64];
                        let count = (end_x - start_x) as usize;
                        row[..count].copy_from_slice(&values[offset..offset + count]);
                        row
                    } else if SELECTED && selection_tile.is_none() {
                        self.selection_cache.row(
                            &self.selection,
                            start_x + i64::from(appearance.offset_x),
                            y + i64::from(appearance.offset_y),
                            (end_x - start_x) as usize,
                        )
                    } else {
                        [1.; 64]
                    };
                    for x in start_x..end_x {
                        let selected = if SELECTED {
                            selection_row[(x - start_x) as usize]
                        } else {
                            1.
                        };
                        if selected == 0. {
                            continue;
                        }
                        // No new coverage or color moment can be contributed once this
                        // immutable stroke's current pressure ceiling is reached. Paper
                        // texture and a changed paint/erase operator must still recompute.
                        if skip_saturated
                            && stroke.wet.is_none()
                            && capped
                            && !paper_texture
                            && stroke.coverage_tool_stable
                            && !stroke.program.airbrush.enabled()
                        {
                            let offset = (y.rem_euclid(64) * 64 + x.rem_euclid(64)) as usize;
                            if prior_coverage.as_ref().map_or(0., |p| p[offset].alpha())
                                >= pressure_opacity.unwrap_or(1.)
                            {
                                continue;
                            }
                        }
                        if opaque_repeat {
                            let offset = (y.rem_euclid(64) * 64 + x.rem_euclid(64)) as usize;
                            if prior_coverage
                                .as_ref()
                                .is_some_and(|p| p[offset].alpha() >= 1.)
                            {
                                continue;
                            }
                        }
                        let mut coverage = if let Some(sample) = &gpu_tip {
                            sample(
                                x as f64 + 0.5 + f64::from(appearance.offset_x),
                                y as f64 + 0.5 + f64::from(appearance.offset_y),
                            )
                        } else if IMAGED {
                            mask_dab
                                .as_ref()
                                .expect("compiled image dab")
                                .coverage(x as f64 + 0.5 - px, y as f64 + 0.5 - py)
                        } else if let Some((core, width)) = round {
                            // Use exact falloff only in the shoulder. Leave a margin for
                            // the original hypot rounding at both boundaries.
                            let dx = x as f64 + 0.5 - px;
                            let dy = y as f64 + 0.5 - py;
                            let d2 = dx * dx + dy * dy;
                            let outer = core + 8. * width.max(0.25);
                            if d2 > outer * outer + 1e-6 {
                                continue;
                            }
                            if d2 < core * core - 1e-6 {
                                1.
                            } else {
                                round_paint::round_coverage(dx, dy, (core, width))
                            }
                        } else {
                            stroke.program.procedural_coverage_with_geometry(
                                x as f64 + 0.5 - px,
                                y as f64 + 0.5 - py,
                                radius,
                                geometry,
                            )
                        };
                        if DUAL {
                            if dual_path {
                                let offset = (y.rem_euclid(64) * 64 + x.rem_euclid(64)) as usize;
                                coverage =
                                    stroke.program.dual.as_ref().expect("dual path").combine(
                                        coverage,
                                        secondary_coverage
                                            .as_ref()
                                            .map_or(0., |p| p[offset].alpha()),
                                    );
                            } else {
                                coverage = dual_dab.as_ref().expect("compiled dual dab").combine(
                                    coverage,
                                    x as f64 + 0.5 + f64::from(appearance.offset_x),
                                    y as f64 + 0.5 + f64::from(appearance.offset_y),
                                );
                            }
                        }
                        let texture_amount = if paper_texture {
                            texture_dab.as_ref().expect("compiled texture").coverage(
                                x as f64 + 0.5 + f64::from(appearance.offset_x),
                                y as f64 + 0.5 + f64::from(appearance.offset_y),
                            )
                        } else {
                            1.
                        };
                        if texture_amount == 0. {
                            continue;
                        }
                        if TEXTURED && !paper_texture {
                            coverage = texture_dab.as_ref().expect("compiled texture").apply(
                                coverage,
                                x as f64 + 0.5 + f64::from(appearance.offset_x),
                                y as f64 + 0.5 + f64::from(appearance.offset_y),
                            );
                        }
                        if smudge.as_ref().is_some_and(|s| s.colored) {
                            coverage = 1.;
                        }
                        if coverage == 0. {
                            continue;
                        }
                        let offset = (y.rem_euclid(64) * 64 + x.rem_euclid(64)) as usize;
                        let before = source
                            .as_ref()
                            .map_or(self.layers[index].default_pixel(x, y), |p| p[offset]);
                        let mut amount = (if SELECTED {
                            coverage * flow * selected
                        } else {
                            coverage * flow
                        }) * if paper_texture { texture_amount } else { 1. };
                        if airbrush_tick {
                            amount = coverage
                                * flow
                                * if SELECTED { selected } else { 1. }
                                * stroke.brush.opacity
                                * pressure_opacity.unwrap_or(1.)
                                * if paper_texture { texture_amount } else { 1. };
                        }
                        let mut paint_color = dab_color;
                        let base = if airbrush_tick {
                            before
                        } else if let Some(wet) = &wet {
                            let (u, v) = geometry.normalized(
                                x as f64 + 0.5 - px,
                                y as f64 + 0.5 - py,
                                radius,
                            );
                            let ink = wet.sample(u.clamp(0., 1.), v.clamp(0., 1.));
                            let ink = wet_color.map_or(ink, |transform| transform.apply(ink));
                            if wet_smudge {
                                // Smudge transports premultiplied color at tool strength,
                                // including transparent ink; it has no paint opacity ledger.
                                paint_color = ink;
                                before
                            } else {
                                let prior = prior_coverage
                                    .as_ref()
                                    .map_or(Pixel::TRANSPARENT, |p| p[offset]);
                                let contribution = Self::wet_contribution(
                                    prior,
                                    ink,
                                    coverage * flow,
                                    pressure_opacity.unwrap_or(1.),
                                )?;
                                if contribution != prior {
                                    coverage_updates.push((offset, contribution));
                                }
                                paint_color = contribution;
                                amount = stroke.brush.opacity
                                    * selected
                                    * if paper_texture { texture_amount } else { 1. };
                                if stroke.before.contains_key(&coord) {
                                    original
                                        .as_ref()
                                        .map_or(self.layers[index].default_pixel(x, y), |p| {
                                            p[offset]
                                        })
                                } else {
                                    before
                                }
                            }
                        } else if capped {
                            let previous =
                                prior_coverage.as_ref().map_or(0., |p| p[offset].alpha());
                            let accumulated = previous
                                + coverage
                                    * flow
                                    * (pressure_opacity.unwrap_or(1.) - previous).max(0.);
                            // f32 accumulation can stop below the ceiling at low flow.
                            // With no increment, the color moment and immutable-base
                            // blend are unchanged too. Keep paper and operator changes.
                            if skip_saturated
                                && accumulated == previous
                                && !paper_texture
                                && stroke.coverage_tool_stable
                            {
                                #[cfg(test)]
                                {
                                    self.stagnant_mix_skips += 1;
                                }
                                continue;
                            }
                            // RGB carries weighted straight color; alpha remains the
                            // pressure coverage ledger. Foreground alpha is captured per stroke.
                            let cache = if color_capped {
                                let prior = prior_coverage
                                    .as_ref()
                                    .map_or(Pixel::TRANSPARENT, |p| p[offset]);
                                let c = dab_color.components();
                                let a = c[3];
                                let delta = accumulated - previous;
                                let old = prior.components();
                                let values = std::array::from_fn::<_, 4, _>(|i| {
                                    if i == 3 {
                                        accumulated
                                    } else {
                                        (old[i] + if a > 0. { c[i] / a * delta } else { 0. })
                                            .min(accumulated)
                                    }
                                });
                                let moment = Pixel::from_premultiplied(values)?;
                                if accumulated > 0. {
                                    paint_color = Pixel::from_straight([
                                        values[0] / accumulated,
                                        values[1] / accumulated,
                                        values[2] / accumulated,
                                        stroke.brush.color.alpha(),
                                    ])?;
                                }
                                moment
                            } else {
                                Pixel::from_straight([0., 0., 0., accumulated])?
                            };
                            if accumulated != previous {
                                coverage_updates.push((offset, cache));
                            }
                            amount = accumulated
                                * stroke.brush.opacity
                                * selected
                                * if paper_texture { texture_amount } else { 1. };
                            if stroke.before.contains_key(&coord) {
                                original
                                    .as_ref()
                                    .map_or(self.layers[index].default_pixel(x, y), |p| p[offset])
                            } else {
                                before
                            }
                        } else {
                            before
                        };
                        let after = if wet_smudge {
                            if mask {
                                let (hide, alpha) = Self::mask_tone(paint_color);
                                before
                                    .mix(Pixel::from_straight([0., 0., 0., hide])?, amount * alpha)
                            } else if alpha_locked {
                                before.paint_preserving_alpha(paint_color, amount)
                            } else {
                                before.mix(paint_color, amount)
                            }
                        } else if let Some(smudge) = &smudge {
                            let dragged = smudge.at(
                                x + i64::from(appearance.offset_x),
                                y + i64::from(appearance.offset_y),
                            );
                            let smudge_amount = if smudge.colored {
                                (if SELECTED { flow * selected } else { flow })
                                    * if paper_texture { texture_amount } else { 1. }
                            } else {
                                amount
                            };
                            if smudge.finger && !mask {
                                if alpha_locked {
                                    before.paint_preserving_alpha(dragged, smudge_amount)
                                } else {
                                    dragged.scaled(smudge_amount).over(before)
                                }
                            } else if alpha_locked {
                                before.paint_preserving_alpha(dragged, amount)
                            } else {
                                before.mix(
                                    dragged,
                                    amount
                                        * if smudge.finger && mask {
                                            stroke.mask_paint.expect("mask target").1
                                        } else {
                                            1.
                                        },
                                )
                            }
                        } else if mask {
                            let (tone, a) = if color_capped || wet.is_some() {
                                Self::mask_tone(paint_color)
                            } else {
                                stroke.mask_paint.expect("mask brush target")
                            };
                            let hide = if erase { 0. } else { tone };
                            let weight = amount * if erase { 1. } else { a };
                            let value = if write_blend == crate::BlendMode::Normal || erase {
                                base.alpha() * (1. - weight) + hide * weight
                            } else {
                                let gray = 1. - hide;
                                let target = 1. - base.alpha();
                                1. - crate::blend_pixel(
                                    Pixel::from_straight([gray, gray, gray, weight])?,
                                    Pixel::from_straight([target, target, target, 1.])?,
                                    write_blend,
                                    (x + i64::from(appearance.offset_x)) as u32,
                                    (y + i64::from(appearance.offset_y)) as u32,
                                    stroke.random_stroke,
                                )
                                .components()[0]
                            };
                            Pixel::from_straight([0., 0., 0., value])?
                        } else if alpha_locked {
                            if write_blend == crate::BlendMode::Normal {
                                base.paint_preserving_alpha(paint_color, amount)
                            } else {
                                base.paint_blended_preserving_alpha(
                                    paint_color,
                                    amount,
                                    write_blend,
                                    (
                                        (x + i64::from(appearance.offset_x)) as u32,
                                        (y + i64::from(appearance.offset_y)) as u32,
                                    ),
                                    stroke.random_stroke,
                                )?
                            }
                        } else if erase {
                            base.scaled(1. - amount)
                        } else {
                            if write_blend == crate::BlendMode::Normal {
                                paint_color.scaled(amount).over(base)
                            } else {
                                crate::blend_pixel(
                                    paint_color.scaled(amount),
                                    base,
                                    write_blend,
                                    (x + i64::from(appearance.offset_x)) as u32,
                                    (y + i64::from(appearance.offset_y)) as u32,
                                    stroke.random_stroke,
                                )
                            }
                        };
                        if opaque_repeat && coverage >= 1. && selected >= 1. {
                            coverage_updates
                                .push((offset, Pixel::from_straight([0., 0., 0., 1.])?));
                        }
                        if before == after {
                            continue;
                        }
                        if private {
                            updates.push((offset, after));
                        } else {
                            pixels.get_or_insert_with(|| {
                                source.as_ref().map_or_else(
                                    || {
                                        (0..4096)
                                            .map(|i| {
                                                self.layers[index].default_pixel(
                                                    tx * 64 + i % 64,
                                                    ty * 64 + i / 64,
                                                )
                                            })
                                            .collect()
                                    },
                                    |p| p.to_vec(),
                                )
                            })[offset] = after;
                        }
                    }
                }
                if !coverage_updates.is_empty() {
                    if stroke
                        .coverage
                        .get(&coord)
                        .is_some_and(Tile::can_edit_private)
                    {
                        Tile::edit_private(
                            stroke.coverage.get_mut(&coord).expect("coverage tile"),
                            &self.pool,
                            &coverage_updates,
                        )?;
                    } else {
                        if !stroke.coverage.contains_key(&coord)
                            && stroke.coverage.len() >= self.options.max_document_tiles
                        {
                            return Err(Error::ResourceLimit(
                                "stroke coverage tile limit; entire stroke rolled back",
                            ));
                        }
                        let mut values = prior_coverage
                            .as_ref()
                            .map_or_else(|| vec![Pixel::TRANSPARENT; 4096], |p| p.to_vec());
                        for (offset, value) in coverage_updates {
                            values[offset] = value;
                        }
                        let tile = Arc::new(Tile::from_pixels(values)?);
                        self.pool.attach(&tile)?;
                        stroke.coverage.insert(coord, tile);
                    }
                }
                drop(prior_coverage);
                drop(original);
                drop(source);
                if !updates.is_empty() {
                    Tile::edit_private(
                        self.layers[index]
                            .tiles
                            .get_mut(&coord)
                            .expect("private tile exists"),
                        &self.pool,
                        &updates,
                    )?;
                    if appearance.offset_x == 0 && appearance.offset_y == 0 {
                        self.dirty_tile(coord);
                    } else {
                        self.dirty.all = true;
                        self.dirty.tiles.clear();
                    }
                    changed = true;
                }
                if let Some(pixels) = pixels {
                    if !self.layers[index].tiles.contains_key(&coord)
                        && self.tile_count() >= self.options.max_document_tiles
                    {
                        return Err(Error::ResourceLimit(
                            "logical document tile limit; entire stroke rolled back",
                        ));
                    }
                    stroke
                        .before
                        .entry(coord)
                        .or_insert_with(|| self.layers[index].tiles.get(&coord).cloned());
                    let tile = Arc::new(Tile::from_pixels(pixels)?);
                    self.pool.attach(&tile)?;
                    self.layers[index].tiles.insert(coord, tile);
                    if appearance.offset_x == 0 && appearance.offset_y == 0 {
                        self.dirty_tile(coord);
                    } else {
                        self.dirty.all = true;
                        self.dirty.tiles.clear();
                    }
                    changed = true;
                }
                self.pool.trim()?;
            }
        }
        Self::commit_wet(stroke, wet)?;
        Ok(changed)
    }

    pub fn undo(&mut self) -> Result<bool> {
        self.idle()?;
        let Some(stored) = self.history.undo.back() else {
            return Ok(false);
        };
        // Read and verify every byte before changing either pixels or the stack.
        let command = stored.materialize_in(Some(&self.pool))?;
        let stored = self.history.undo.pop_back().expect("checked history");
        self.apply_history(&command, false);
        self.history.redo.push(stored);
        Ok(true)
    }

    pub fn redo(&mut self) -> Result<bool> {
        self.idle()?;
        let Some(stored) = self.history.redo.last() else {
            return Ok(false);
        };
        let command = stored.materialize_in(Some(&self.pool))?;
        let stored = self.history.redo.pop().expect("checked history");
        self.apply_history(&command, true);
        self.history.undo.push_back(stored);
        Ok(true)
    }

    fn apply_history(&mut self, command: &Command, forward: bool) {
        match command {
            Command::Canvas {
                before_size,
                after_size,
                before,
                after,
                selection,
            } => {
                let size = if forward { after_size } else { before_size };
                self.width = size[0];
                self.height = size[1];
                self.dpi = size[2];
                self.layers = if forward {
                    after.clone()
                } else {
                    before.clone()
                };
                self.selection = if forward {
                    selection.1.clone()
                } else {
                    selection.0.clone()
                };
                self.selection_cache.clear();
                self.dirty_all();
            }
            Command::LayerEdit {
                before,
                after,
                selection,
            } => {
                if let Some((a, b)) = selection {
                    self.selection = if forward { b.clone() } else { a.clone() };
                    self.selection_cache.clear();
                }
                let layers = if forward { after } else { before };
                if before.iter().map(|l| l.id).ne(after.iter().map(|l| l.id)) {
                    // Structural result edits carry complete forests on both sides.
                    self.layers = layers.clone();
                } else {
                    for layer in layers {
                        if let Some(at) = self.layers.iter().position(|l| l.id == layer.id) {
                            self.layers[at] = layer.clone();
                        }
                    }
                }
                self.dirty_all();
            }
            Command::Selection { before, after } => {
                self.selection = if forward {
                    after.clone()
                } else {
                    before.clone()
                };
                self.selection_cache.clear();
                self.bump_revision();
            }
            Command::Structure { before, after } => {
                self.apply_structure(if forward { after } else { before });
                self.dirty_all();
            }
            Command::ReplaceBatch {
                before,
                after,
                pixels,
            } => {
                let nodes = if forward { after } else { before };
                let ids: BTreeSet<_> = nodes.iter().map(|l| l.id).collect();
                self.layers.retain(|l| ids.contains(&l.id));
                for layer in pixels {
                    if ids.contains(&layer.id) && !self.layers.iter().any(|l| l.id == layer.id) {
                        self.layers.push(layer.clone());
                    }
                }
                self.apply_structure(nodes);
                self.dirty_all();
            }
            Command::RemoveBatch {
                before,
                after,
                removed,
            } => {
                if forward {
                    let ids: BTreeSet<_> = removed.iter().map(|l| l.id).collect();
                    self.layers.retain(|l| !ids.contains(&l.id));
                    self.apply_structure(after);
                } else {
                    self.layers.extend(removed.iter().cloned());
                    self.apply_structure(before);
                }
                self.dirty_all();
            }
            Command::RemoveTree { index, layers } => {
                if forward {
                    self.layers.drain(*index..index + layers.len());
                } else {
                    self.layers.splice(*index..*index, layers.iter().cloned());
                }
                self.dirty_all();
            }
            Command::Stroke { layer, changes } => {
                let index = self.layer_index(*layer).expect("history layer dependency");
                for change in changes {
                    Self::restore_tile(
                        &mut self.layers[index],
                        change.coord,
                        if forward {
                            change.after.clone()
                        } else {
                            change.before.clone()
                        },
                    );
                    if self.layers[index].appearance.offset_x != 0
                        || self.layers[index].appearance.offset_y != 0
                    {
                        self.dirty.all = true;
                        self.dirty.tiles.clear();
                    } else {
                        self.dirty_tile(change.coord);
                    }
                }
                self.bump_revision();
            }
            Command::AddLayer { index, layer } => {
                if forward {
                    self.layers.insert(*index, layer.clone());
                } else {
                    self.layers.remove(*index);
                }
                self.dirty_all();
            }
            Command::RemoveLayer { index, layer } => {
                if forward {
                    self.layers.remove(*index);
                } else {
                    self.layers.insert(*index, layer.clone());
                }
                self.dirty_all();
            }
            Command::Appearance {
                layer,
                before,
                after,
            } => {
                let index = self.layer_index(*layer).expect("history dependency");
                self.layers[index].appearance = if forward { *after } else { *before };
                self.dirty_all();
            }
            Command::Properties {
                layer,
                before,
                after,
            } => {
                let index = self.layer_index(*layer).expect("history layer dependency");
                self.layers[index].properties = if forward { *after } else { *before };
                self.dirty_all();
            }
        }
        self.ensure_active_layer();
    }
}

#[cfg(test)]
#[path = "tests/mod_paging_failures.rs"]
mod paging_failures;

#[cfg(test)]
#[path = "tests/mod_dual_path_tests.rs"]
mod dual_path_tests;

#[cfg(test)]
#[path = "tests/mod_mix_performance_tests.rs"]
mod mix_performance_tests;

#[cfg(test)]
#[path = "tests/mod_dual_sizing_tests.rs"]
mod dual_sizing_tests;

#[cfg(test)]
#[path = "stroke/document_input_work_tests.rs"]
mod input_work_tests;

impl Stroke {
    fn update_tip_direction(&mut self, point: InputPoint) {
        let dx = point.x - self.tip_direction_anchor.x;
        let dy = point.y - self.tip_direction_anchor.y;
        let distance = dx.hypot(dy);
        if distance < 0.75 {
            return;
        }
        let target = dy.atan2(dx);
        let length = (f64::from(self.brush.radius) * 0.3).clamp(1.0, 8.0);
        self.tip_direction = Some(match self.tip_direction {
            None => target,
            Some(angle) => {
                let delta = (target - angle).sin().atan2((target - angle).cos());
                angle + delta * (-(-distance / length).exp_m1())
            }
        });
        self.tip_direction_anchor = point;
        if self.initial_direction.is_none() {
            self.initial_direction = self.tip_direction;
        }
    }
}

#[cfg(test)]
#[path = "tests/mod_tip_direction_stability_tests.rs"]
mod tip_direction_stability_tests;

#[cfg(test)]
mod shared_stroke_history_tests;

#[cfg(test)]
include!("tests/mod_standalone.rs");
