pub(crate) mod history_storage;
use crate::{
    history_storage::Payload, Layer, LayerId, LayerProperties, Result, Tile, TileCoord, TILE_BYTES,
};
use std::{collections::VecDeque, sync::Arc};

/// Stable operation metadata; reading it never materializes history pixel payloads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum HistoryAction {
    Initial = 0,
    Brush = 1,
    Eraser = 2,
    SelectAll = 3,
    Selection = 4,
    Deselect = 5,
    InvertSelection = 6,
    AddLayer = 7,
    RemoveLayer = 8,
    LayerProperties = 9,
    LayerBlend = 10,
    LayerFill = 11,
    LayerLocks = 12,
    MoveLayer = 13,
    Group = 14,
    Ungroup = 15,
    Reparent = 16,
    Mask = 17,
    Clipping = 18,
    Truncated = 19,
    EllipseSelection = 20,
    LassoSelection = 21,
    MagicSelection = 22,
    PolygonSelection = 24,
    Bucket = 25,
    Smudge = 26,
    DuplicateLayers = 27,
    PasteLayers = 28,
    MergeLayers = 29,
    Liquify = 30,
    LiquifyPush = 31,
    LiquifyBloat = 32,
    LiquifyTwirl = 33,
    LiquifyReconstruct = 34,
    LiquifyReset = 35,
    PlaceImage = 36,
    Transform = 37,
    Rasterize = 38,
    FlipHorizontal = 39,
    FlipVertical = 40,
    ClearSelectionPixels = 41,
    Curves = 42,
    Levels = 43,
    HueSaturation = 44,
    LayerAlphaSelection = 45,
    ResizeCanvas = 46,
    RotateClockwise = 47,
    RotateCounterclockwise = 48,
    FeatherSelection = 49,
    CopySelectionLayer = 50,
    CutSelectionLayer = 51,
    FillSelection = 52,
    StrokeSelection = 53,
    GaussianBlur = 54,
    RadialBlur = 56,
    BoxBlur = 57,
    Sharpen = 58,
    Noise = 59,
    Pixelate = 60,
    FindEdges = 61,
    TextLayer = 62,
    ColorBalance = 63,
    BlackWhite = 64,
    /// Automatic release of clipped layers whose base went away.
    ReleaseClipping = 23,
}

#[derive(Clone, Debug)]
pub(crate) struct TileChange {
    pub coord: TileCoord,
    pub before: Option<Arc<Tile>>,
    pub after: Option<Arc<Tile>>,
}

#[derive(Clone, Debug)]
pub(crate) enum Command {
    Canvas {
        before_size: [u32; 3],
        after_size: [u32; 3],
        before: Vec<Layer>,
        after: Vec<Layer>,
        selection: (crate::Selection, crate::Selection),
    },
    LayerEdit {
        selection: Option<(crate::Selection, crate::Selection)>,
        before: Vec<Layer>,
        after: Vec<Layer>,
    },
    Selection {
        before: crate::Selection,
        after: crate::Selection,
    },
    /// Only empty groups may be added/removed by this metadata-only command.
    Structure {
        before: Vec<Layer>,
        after: Vec<Layer>,
    },
    /// Metadata plus pixel payloads for nodes added/removed atomically.
    ReplaceBatch {
        before: Vec<Layer>,
        after: Vec<Layer>,
        pixels: Vec<Layer>,
    },
    RemoveBatch {
        before: Vec<Layer>,
        after: Vec<Layer>,
        removed: Vec<Layer>,
    },
    RemoveTree {
        index: usize,
        layers: Vec<Layer>,
    },
    Stroke {
        layer: LayerId,
        changes: Vec<TileChange>,
    },
    AddLayer {
        index: usize,
        layer: Layer,
    },
    RemoveLayer {
        index: usize,
        layer: Layer,
    },
    Appearance {
        layer: LayerId,
        before: crate::LayerAppearance,
        after: crate::LayerAppearance,
    },
    Properties {
        layer: LayerId,
        before: LayerProperties,
        after: LayerProperties,
    },
}

#[derive(Debug)]
pub(crate) enum StoredCommand {
    Inline(Command, HistoryAction),
    Encoded(Payload, HistoryAction),
    /// Result references: pixel residency and cold backing belong to PagePool.
    Paged(Command, HistoryAction, usize),
}
/// Verification identities live for one private history transaction only.
/// Pixels remain immutable; later requests always re-check backing storage.
#[derive(Default)]
pub(crate) struct HistoryVerification {
    seen: std::collections::BTreeSet<u64>,
}
impl HistoryVerification {
    const MAX_IDENTITIES: usize = 65_536;
    fn verify(&mut self, tile: &Arc<Tile>) -> Result<()> {
        if self.seen.contains(&tile.id) {
            return Ok(());
        }
        tile.verify_storage()?;
        // A full cache reduces reuse, never rejects an otherwise valid edit.
        if self.seen.len() < Self::MAX_IDENTITIES {
            self.seen.insert(tile.id);
        }
        Ok(())
    }
}

#[cfg(test)]
thread_local! {
    static FORCE_ENCODED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
/// Codec failure tests explicitly select the fallback backend.
#[cfg(test)]
pub(crate) fn force_encoded_for_test(enabled: bool) {
    FORCE_ENCODED.with(|flag| flag.set(enabled));
}

impl StoredCommand {
    #[cfg(test)]
    pub fn prepare(command: &Command, max_bytes: usize) -> Result<Self> {
        Self::prepare_in(command, max_bytes, paint_storage::ScratchSpace::system())
    }
    pub fn prepare_in(
        command: &Command,
        max_bytes: usize,
        storage: Arc<paint_storage::ScratchSpace>,
    ) -> Result<Self> {
        if command.bytes() <= max_bytes {
            Ok(Self::Inline(command.clone(), command.action()))
        } else {
            Ok(Self::Encoded(
                Payload::encode_in(command, max_bytes - 128, storage)?,
                command.action(),
            ))
        }
    }
    /// Reuse immutable results for long tasks whose tiles already belong to the
    /// document cache. Metadata has a history budget; pixels keep the existing
    /// shared residency/scratch budgets instead of a second encoded copy.
    pub fn prepare_result_in(
        command: &Command,
        max_bytes: usize,
        pool: &Arc<crate::page_pool::PagePool>,
    ) -> Result<Self> {
        #[cfg(test)]
        if FORCE_ENCODED.with(|flag| flag.get()) {
            return Self::prepare_in(command, max_bytes, pool.storage());
        }
        if command.bytes() > max_bytes || matches!(command, Command::Stroke { .. }) {
            let retained = if let Command::Stroke { changes, .. } = command {
                // Charge the change table plus a conservative allowance per
                // tile reference for Tile/Page/cache bookkeeping. No pixel pins.
                let bytes = changes
                    .len()
                    .saturating_mul(std::mem::size_of::<TileChange>() + 2 * 256)
                    .saturating_add(128);
                let managed = changes.iter().all(|change| {
                    change
                        .before
                        .iter()
                        .chain(&change.after)
                        .all(|tile| tile.belongs_to(pool))
                });
                Some((bytes, managed))
            } else if let Command::LayerEdit {
                before,
                after,
                selection,
            } = command
            {
                let mut bytes = selection
                    .as_ref()
                    .map_or(0, |(a, b)| {
                        a.retained_bytes().saturating_add(b.retained_bytes())
                    })
                    .saturating_add(128);
                let mut managed = true;
                for layer in before.iter().chain(after) {
                    // Layer/placed geometry, map nodes and page identities; no pixel pins.
                    bytes = bytes.saturating_add(2048).saturating_add(layer.name.len() + layer.filter_bytes());
                    for tile in layer
                        .tiles
                        .values()
                        .chain(layer.placed.iter().flat_map(|p| p.source.tiles.values()))
                    {
                        bytes = bytes.saturating_add(512);
                        managed &= tile.belongs_to(pool);
                    }
                }
                Some((bytes, managed))
            } else if let Command::Canvas { before, after, .. } = command {
                // Keep dimensions, selections and layer metadata in the history
                // budget; pixel storage stays in the document's managed pages.
                let mut pixel_bytes = 0usize;
                let mut reference_bytes = 0usize;
                let mut managed = true;
                for layer in before.iter().chain(after) {
                    pixel_bytes = pixel_bytes
                        .saturating_add(layer.retained_tile_count().saturating_mul(TILE_BYTES));
                    reference_bytes = reference_bytes.saturating_add(layer.name.len() + layer.filter_bytes());
                    for tile in layer
                        .tiles
                        .values()
                        .chain(layer.placed.iter().flat_map(|p| p.source.tiles.values()))
                    {
                        reference_bytes = reference_bytes.saturating_add(512);
                        managed &= tile.belongs_to(pool);
                    }
                }
                Some((
                    command
                        .bytes()
                        .saturating_sub(pixel_bytes)
                        .saturating_add(reference_bytes),
                    managed,
                ))
            } else {
                None
            };
            if let Some((bytes, true)) = retained {
                if bytes <= max_bytes {
                    return Ok(Self::Paged(command.clone(), command.action(), bytes));
                }
            }
        }
        Self::prepare_in(command, max_bytes, pool.storage())
    }
    #[cfg(test)]
    pub fn materialize(&self) -> Result<Command> {
        self.materialize_in(None)
    }
    pub fn materialize_in(
        &self,
        pool: Option<&Arc<crate::page_pool::PagePool>>,
    ) -> Result<Command> {
        self.materialize_verified_in(pool, &mut HistoryVerification::default())
    }
    pub(crate) fn materialize_verified_in(
        &self,
        pool: Option<&Arc<crate::page_pool::PagePool>>,
        verified: &mut HistoryVerification,
    ) -> Result<Command> {
        match self {
            Self::Inline(command, _) | Self::Paged(command, _, _) => {
                // Inline history now retains identities, including cold pages.
                // Validate those pages before moving either history stack.
                command.verify_tiles(verified)?;
                if let Some(pool) = pool {
                    pool.trim()?;
                }
                Ok(command.clone())
            }
            Self::Encoded(payload, _) => payload.decode_in(pool),
        }
    }
    fn bytes(&self) -> usize {
        match self {
            Self::Inline(command, _) => command.bytes(),
            Self::Encoded(payload, _) => payload.memory_bytes() + 128,
            Self::Paged(_, _, bytes) => *bytes,
        }
    }
    fn disk_bytes(&self) -> u64 {
        match self {
            Self::Inline(..) | Self::Paged(..) => 0,
            Self::Encoded(payload, _) => payload.disk_bytes(),
        }
    }
    pub fn action(&self) -> HistoryAction {
        match self {
            Self::Inline(_, a) | Self::Encoded(_, a) | Self::Paged(_, a, _) => *a,
        }
    }
    pub fn with_action(mut self, action: HistoryAction) -> Self {
        match &mut self {
            Self::Inline(_, a) | Self::Encoded(_, a) | Self::Paged(_, a, _) => *a = action,
        };
        self
    }
}

pub(crate) const MAX_DISK_HISTORY_BYTES: u64 = 4 * 1024 * 1024 * 1024;

impl Command {
    pub fn action(&self) -> HistoryAction {
        use HistoryAction::*;
        match self {
            Self::Canvas { .. } => ResizeCanvas,
            Self::LayerEdit { .. } => Transform,
            Self::Stroke { .. } => Brush,
            Self::Selection { .. } => Selection,
            Self::AddLayer { layer, .. } => {
                if layer.mask {
                    Mask
                } else {
                    AddLayer
                }
            }
            Self::ReplaceBatch { .. } => MergeLayers,
            Self::RemoveLayer { .. } | Self::RemoveTree { .. } | Self::RemoveBatch { .. } => {
                RemoveLayer
            }
            Self::Properties { .. } => LayerProperties,
            Self::Appearance { before, after, .. } => {
                if before.offset_x != after.offset_x || before.offset_y != after.offset_y {
                    MoveLayer
                } else if before.blend != after.blend {
                    LayerBlend
                } else if before.fill != after.fill {
                    LayerFill
                } else {
                    LayerLocks
                }
            }
            Self::Structure { before, after } => {
                if after.len() > before.len() {
                    Group
                } else if after.len() < before.len() {
                    Ungroup
                } else if before
                    .iter()
                    .zip(after)
                    .any(|(a, b)| a.clipped != b.clipped)
                {
                    Clipping
                } else {
                    Reparent
                }
            }
        }
    }
    fn verify_tiles(&self, verified: &mut HistoryVerification) -> Result<()> {
        let mut verify = |tile: &Arc<Tile>| verified.verify(tile);
        match self {
            Self::Canvas { before, after, .. } | Self::LayerEdit { before, after, .. } => {
                for layer in before.iter().chain(after) {
                    for tile in layer
                        .tiles
                        .values()
                        .chain(layer.placed.iter().flat_map(|p| p.source.tiles.values()))
                    {
                        verify(tile)?;
                    }
                }
            }
            Self::Structure { .. } | Self::Selection { .. } => {}
            Self::ReplaceBatch { pixels: layers, .. }
            | Self::RemoveTree { layers, .. }
            | Self::RemoveBatch {
                removed: layers, ..
            } => {
                for layer in layers {
                    for tile in layer
                        .tiles
                        .values()
                        .chain(layer.placed.iter().flat_map(|p| p.source.tiles.values()))
                    {
                        verify(tile)?;
                    }
                }
            }
            Self::Stroke { changes, .. } => {
                for change in changes {
                    for tile in change.before.iter().chain(&change.after) {
                        verify(tile)?;
                    }
                }
            }
            Self::AddLayer { layer, .. } | Self::RemoveLayer { layer, .. } => {
                for tile in layer
                    .tiles
                    .values()
                    .chain(layer.placed.iter().flat_map(|p| p.source.tiles.values()))
                {
                    verify(tile)?;
                }
            }
            Self::Properties { .. } | Self::Appearance { .. } => {}
        }
        Ok(())
    }
    pub fn bytes(&self) -> usize {
        // Conservative bound: count both before and after even when shared by adjacent commands.
        let payload = match self {
            Self::Canvas {
                before,
                after,
                selection,
                ..
            } => {
                selection.0.retained_bytes()
                    + selection.1.retained_bytes()
                    + before
                        .iter()
                        .chain(after)
                        .map(|l| l.retained_tile_count() * TILE_BYTES + 2048)
                        .sum::<usize>()
            }
            Self::LayerEdit {
                before,
                after,
                selection,
            } => {
                selection.as_ref().map_or(0, |(a, b)| {
                    a.retained_bytes().saturating_add(b.retained_bytes())
                }) + before
                    .iter()
                    .chain(after)
                    .map(|l| l.retained_tile_count() * TILE_BYTES + 2048)
                    .sum::<usize>()
            }
            Self::Selection { before, after } => (before.steps().len() + after.steps().len()) * 64,
            Self::Structure { before, after } => before
                .iter()
                .chain(after)
                .map(|l| {
                    l.name.len() + l.filter_bytes()
                        + 128
                        + l.placed
                            .as_ref()
                            .map_or(0, |p| p.source.tiles.len() * TILE_BYTES + 512)
                })
                .sum(),
            Self::ReplaceBatch {
                before,
                after,
                pixels: removed,
            }
            | Self::RemoveBatch {
                before,
                after,
                removed,
            } => {
                before
                    .iter()
                    .chain(after)
                    .map(|l| {
                        l.name.len() + l.filter_bytes()
                            + 128
                            + l.placed
                                .as_ref()
                                .map_or(0, |p| p.source.tiles.len() * TILE_BYTES + 512)
                    })
                    .sum::<usize>()
                    + removed
                        .iter()
                        .map(|l| l.retained_tile_count() * TILE_BYTES + l.name.len() + l.filter_bytes() + 128)
                        .sum::<usize>()
            }
            Self::RemoveTree { layers, .. } => layers
                .iter()
                .map(|l| l.retained_tile_count() * TILE_BYTES + l.name.len() + l.filter_bytes() + 128)
                .sum(),
            Self::Stroke { changes, .. } => changes.len() * (2 * TILE_BYTES + 128),
            Self::AddLayer { layer, .. } | Self::RemoveLayer { layer, .. } => {
                layer.retained_tile_count() * TILE_BYTES + layer.name.len() + layer.filter_bytes()
            }
            Self::Properties { .. } | Self::Appearance { .. } => 0,
        };
        payload + 128
    }
}

#[derive(Debug, Default)]
pub(crate) struct History {
    pub undo: VecDeque<StoredCommand>,
    pub redo: Vec<StoredCommand>,
    pub bytes: usize,
    pub disk_bytes: u64,
    pub evicted: bool,
}

impl History {
    pub fn commit(&mut self, command: StoredCommand, max_bytes: usize, max_commands: usize) {
        self.bytes -= self.redo.iter().map(StoredCommand::bytes).sum::<usize>();
        self.disk_bytes -= self.redo.iter().map(StoredCommand::disk_bytes).sum::<u64>();
        self.redo.clear();
        self.bytes += command.bytes();
        self.disk_bytes += command.disk_bytes();
        self.undo.push_back(command);
        self.trim(max_bytes, max_commands, MAX_DISK_HISTORY_BYTES);
    }
    fn trim(&mut self, max_bytes: usize, max_commands: usize, max_disk_bytes: u64) {
        while self.bytes > max_bytes
            || self.disk_bytes > max_disk_bytes
            || self.undo.len() > max_commands
        {
            if let Some(oldest) = self.undo.pop_front() {
                self.evicted = true;
                self.bytes -= oldest.bytes();
                self.disk_bytes -= oldest.disk_bytes();
            } else {
                break;
            }
        }
    }
    /// Applying a smaller command limit evicts the oldest undo records and marks the boundary
    /// unreachable, exactly like committing past the limit. The redo branch is dropped, since a
    /// record that no longer fits behind the new limit cannot stay redoable.
    pub fn apply_command_limit(&mut self, max_commands: usize) {
        if max_commands == 0 {
            return;
        }
        self.bytes -= self.redo.iter().map(StoredCommand::bytes).sum::<usize>();
        self.disk_bytes -= self.redo.iter().map(StoredCommand::disk_bytes).sum::<u64>();
        self.redo.clear();
        while self.undo.len() > max_commands {
            if let Some(oldest) = self.undo.pop_front() {
                self.evicted = true;
                self.bytes -= oldest.bytes();
                self.disk_bytes -= oldest.disk_bytes();
            } else {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history_verifies_shared_cold_pages_once_without_loading_or_evicting_pixels() {
        let pool = crate::page_pool::PagePool::new(1, 1 << 20);
        let cold = Arc::new(Tile::default());
        pool.attach(&cold).unwrap();
        let hot = Arc::new(Tile::from_pixels(vec![crate::Pixel::WHITE; 4096]).unwrap());
        pool.attach(&hot).unwrap();
        let mut layer = Layer::new(1, "shared".into());
        layer.tiles.insert(TileCoord { x: 0, y: 0 }, cold.clone());
        layer.tiles.insert(TileCoord { x: 1, y: 0 }, hot.clone());
        let command = Command::LayerEdit {
            before: vec![layer.clone()],
            after: vec![layer],
            selection: None,
        };
        let stored = StoredCommand::prepare_result_in(&command, 8192, &pool).unwrap();
        let before = pool.stats();
        stored.materialize_in(Some(&pool)).unwrap();
        let after = pool.stats();
        assert_eq!(after.resident_tiles, before.resident_tiles);
        assert_eq!(
            after.page_reads,
            before.page_reads + 1,
            "shared before/after page verified only once"
        );
        assert_eq!(after.page_writes, before.page_writes);
        // If verification had loaded the cold page, accessing it now would not
        // require another read, and the original hot tile would be evicted.
        cold.try_pixels().unwrap();
        assert_eq!(pool.stats().page_reads, after.page_reads + 1);
        drop(hot.try_pixels().unwrap());
        pool.trim().unwrap();
        pool.corrupt_for_test();
        assert!(stored.materialize_in(Some(&pool)).is_err());
    }
    #[test]
    fn transaction_verification_reuses_cold_pages_but_next_request_rechecks() {
        let pool = crate::page_pool::PagePool::new(1, 1 << 20);
        let cold = Arc::new(Tile::default());
        pool.attach(&cold).unwrap();
        pool.attach(&Arc::new(
            Tile::from_pixels(vec![crate::Pixel::WHITE; 4096]).unwrap(),
        ))
        .unwrap();
        let mut layer = Layer::new(1, "shared transaction".into());
        layer.tiles.insert(TileCoord { x: 0, y: 0 }, cold);
        let command = Command::LayerEdit {
            before: vec![layer.clone()],
            after: vec![layer],
            selection: None,
        };
        let first = StoredCommand::prepare_result_in(&command, 8192, &pool).unwrap();
        let second = StoredCommand::prepare_result_in(&command, 8192, &pool).unwrap();
        let mut verified = HistoryVerification::default();
        let before = pool.stats();
        first
            .materialize_verified_in(Some(&pool), &mut verified)
            .unwrap();
        second
            .materialize_verified_in(Some(&pool), &mut verified)
            .unwrap();
        assert_eq!(pool.stats().page_reads, before.page_reads + 1);
        assert_eq!(pool.stats().resident_tiles, before.resident_tiles);
        assert_eq!(verified.seen.len(), 1);
        second.materialize_in(Some(&pool)).unwrap();
        assert_eq!(pool.stats().page_reads, before.page_reads + 2);
        pool.corrupt_for_test();
        assert!(first.materialize_in(Some(&pool)).is_err());
    }
    #[test]
    fn full_transaction_verification_cache_falls_back_without_skipping_checks() {
        let pool = crate::page_pool::PagePool::new(1, 1 << 20);
        let cold = Arc::new(Tile::default());
        pool.attach(&cold).unwrap();
        pool.attach(&Arc::new(
            Tile::from_pixels(vec![crate::Pixel::WHITE; 4096]).unwrap(),
        ))
        .unwrap();
        let mut verified = HistoryVerification::default();
        verified
            .seen
            .extend((u64::MAX - HistoryVerification::MAX_IDENTITIES as u64)..u64::MAX);
        let before = pool.stats().page_reads;
        verified.verify(&cold).unwrap();
        verified.verify(&cold).unwrap();
        assert_eq!(pool.stats().page_reads, before + 2);
        assert_eq!(verified.seen.len(), HistoryVerification::MAX_IDENTITIES);
        pool.corrupt_for_test();
        assert!(verified.verify(&cold).is_err());
    }
    #[test]
    fn result_references_require_managed_tiles_and_metadata_budget() {
        let pool = crate::page_pool::PagePool::new(4, 1 << 20);
        let tile = Arc::new(Tile::default());
        let command = Command::Stroke {
            layer: 1,
            changes: vec![TileChange {
                coord: TileCoord { x: 0, y: 0 },
                before: None,
                after: Some(tile.clone()),
            }],
        };
        assert!(matches!(
            StoredCommand::prepare_result_in(&command, 1024, &pool).unwrap(),
            StoredCommand::Encoded(..)
        ));
        crate::history_storage::fail_writes_for_test(true);
        let failed = StoredCommand::prepare_result_in(&command, 128, &pool);
        crate::history_storage::fail_writes_for_test(false);
        assert!(failed.is_err());
        pool.attach(&tile).unwrap();
        assert!(matches!(
            StoredCommand::prepare_result_in(&command, 128, &pool).unwrap(),
            StoredCommand::Encoded(..)
        ));
        let result = StoredCommand::prepare_result_in(&command, 1024, &pool)
            .unwrap()
            .with_action(HistoryAction::Liquify);
        assert!(matches!(result, StoredCommand::Paged(..)));
        assert!(result.bytes() <= 1024);
        assert_eq!(result.disk_bytes(), 0);
        assert_eq!(result.action(), HistoryAction::Liquify);
        let foreign = crate::page_pool::PagePool::new(4, 1 << 20);
        assert!(matches!(
            StoredCommand::prepare_result_in(&command, 1024, &foreign).unwrap(),
            StoredCommand::Encoded(..)
        ));
    }
    #[test]
    fn result_metadata_eviction_releases_old_identities() {
        let pool = crate::page_pool::PagePool::new(4, 1 << 20);
        let mut history = History::default();
        let mut first = None;
        for x in 0..2 {
            let tile = Arc::new(Tile::default());
            pool.attach(&tile).unwrap();
            if x == 0 {
                first = Some(Arc::downgrade(&tile));
            }
            let command = Command::Stroke {
                layer: 1,
                changes: vec![TileChange {
                    coord: TileCoord { x, y: 0 },
                    before: None,
                    after: Some(tile),
                }],
            };
            history.commit(
                StoredCommand::prepare_result_in(&command, 1024, &pool).unwrap(),
                1024,
                100,
            );
        }
        assert_eq!(history.undo.len(), 1);
        assert!(history.evicted);
        assert!(history.bytes <= 1024);
        assert!(first.unwrap().upgrade().is_none());
        drop(history);
        assert_eq!(pool.stats().registered_tiles, 0);
    }
    #[test]
    fn layer_result_references_require_owned_pages_and_count_selection_metadata() {
        let pool = crate::page_pool::PagePool::new(4, 1 << 20);
        let tile = Arc::new(Tile::default());
        let mut layer = Layer::new(1, "result".into());
        layer.tiles.insert(TileCoord { x: 0, y: 0 }, tile.clone());
        let mut command = Command::LayerEdit {
            before: vec![layer.clone()],
            after: vec![layer],
            selection: None,
        };
        assert!(matches!(
            StoredCommand::prepare_result_in(&command, 8192, &pool).unwrap(),
            StoredCommand::Encoded(..)
        ));
        pool.attach(&tile).unwrap();
        assert!(matches!(
            StoredCommand::prepare_result_in(&command, 8192, &pool).unwrap(),
            StoredCommand::Paged(..)
        ));
        assert!(matches!(
            StoredCommand::prepare_result_in(&command, 1024, &pool).unwrap(),
            StoredCommand::Encoded(..)
        ));
        let foreign = crate::page_pool::PagePool::new(4, 1 << 20);
        assert!(matches!(
            StoredCommand::prepare_result_in(&command, 8192, &foreign).unwrap(),
            StoredCommand::Encoded(..)
        ));
        let selection = crate::Selection::default();
        let mut shape =
            crate::SelectionShape::geometry(crate::SelectionKind::Mask, 0., 0., 128., 128., false);
        shape.mask =
            Some(crate::SelectionMask::from_alpha(128, 128, vec![128; 128 * 128]).unwrap());
        let selection = selection
            .apply_shape(Some(shape), crate::SelectionOperation::Replace, 128, 128)
            .unwrap();
        if let Command::LayerEdit {
            selection: pair, ..
        } = &mut command
        {
            *pair = Some((selection.clone(), selection));
        }
        assert!(matches!(
            StoredCommand::prepare_result_in(&command, 8192, &pool).unwrap(),
            StoredCommand::Encoded(..)
        ));
    }
    #[test]
    fn disk_quota_evicts_oldest_and_deletes_only_its_backing() {
        let command = Command::Stroke {
            layer: 1,
            changes: vec![TileChange {
                coord: TileCoord { x: 0, y: 0 },
                before: None,
                after: Some(Arc::new(Tile::default())),
            }],
        };
        let first = StoredCommand::prepare(&command, 128).unwrap();
        let second = StoredCommand::prepare(&command, 128)
            .unwrap()
            .with_action(HistoryAction::Eraser);
        let StoredCommand::Encoded(a, _) = &first else {
            unreachable!()
        };
        let StoredCommand::Encoded(b, _) = &second else {
            unreachable!()
        };
        let paths = (a.disk_path_for_test(), b.disk_path_for_test());
        let length = b.disk_bytes();
        let mut history = History::default();
        history.commit(first, 1024, 100);
        history.commit(second, 1024, 100);
        history.trim(1024, 100, length);
        assert_eq!(history.undo.len(), 1);
        assert_eq!(history.undo.back().unwrap().action(), HistoryAction::Eraser);
        assert_eq!(history.disk_bytes, length);
        assert!(!paths.0.exists());
        assert!(paths.1.exists());
        history.undo.back().unwrap().materialize().unwrap();
        drop(history);
        assert!(!paths.1.exists());
    }
    #[test]
    fn lowering_the_command_limit_evicts_oldest_and_drops_redo() {
        let command = Command::Stroke {
            layer: 1,
            changes: vec![TileChange {
                coord: TileCoord { x: 0, y: 0 },
                before: None,
                after: Some(Arc::new(Tile::default())),
            }],
        };
        let mut history = History::default();
        for index in 0..5 {
            let action = if index % 2 == 0 {
                HistoryAction::Brush
            } else {
                HistoryAction::Eraser
            };
            history.commit(
                StoredCommand::prepare(&command, 4096)
                    .unwrap()
                    .with_action(action),
                1 << 20,
                100,
            );
        }
        assert_eq!(history.undo.len(), 5);
        assert!(!history.evicted);
        // A smaller limit keeps the newest records and marks the boundary unreachable.
        history.apply_command_limit(2);
        assert_eq!(history.undo.len(), 2);
        assert!(history.evicted);
        // Command 5 (index 4) is a brush, so the brush is the newest surviving record.
        assert_eq!(history.undo.back().unwrap().action(), HistoryAction::Brush);
        // Dropping the newest three leaves an eraser at the evicted boundary.
        assert_eq!(history.redo.len(), 0);
        // Undoing twice would present the erased records again; the limit change drops that branch.
        let first = StoredCommand::prepare(&command, 4096)
            .unwrap()
            .with_action(HistoryAction::Brush);
        let mut branched = History::default();
        branched.commit(first, 1 << 20, 100);
        branched.commit(
            StoredCommand::prepare(&command, 4096)
                .unwrap()
                .with_action(HistoryAction::Eraser),
            1 << 20,
            100,
        );
        // Simulate one undo: the newest record moves to the redo branch.
        let moved = branched.undo.pop_back().unwrap();
        branched.bytes -= moved.bytes();
        branched.disk_bytes -= moved.disk_bytes();
        branched.redo.push(moved);
        assert_eq!((branched.undo.len(), branched.redo.len()), (1, 1));
        branched.apply_command_limit(1);
        assert_eq!((branched.undo.len(), branched.redo.len()), (1, 0));
        // A zero limit is rejected by the caller, so it must never silently wipe the history.
        history.apply_command_limit(0);
        assert_eq!(history.undo.len(), 2);
        // Raising the limit only affects future commits.
        let before = history.bytes;
        history.apply_command_limit(64);
        assert_eq!(history.undo.len(), 2);
        assert_eq!(history.bytes, before);
    }
}
