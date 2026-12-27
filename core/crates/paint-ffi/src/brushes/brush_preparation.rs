//! Immutable prepared revisions; compilation runs outside document execution pools.
use crate::{
    api::*,
    error::{ApiError, ApiResult},
    file_job::io_error,
};
use paint_core::BrushCatalog;
use paint_io::brush_resource::{Interpretation, ResourceStore, StoredMask};
use paint_io::brush_source::ValidatedSource;
use paint_task::{Priority, TaskError, TaskPool, TaskTicket};
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, OnceLock, Weak},
    thread,
    time::Duration,
};
fn task_error(e: TaskError) -> ApiError {
    ApiError::new(
        match e {
            TaskError::Cancelled | TaskError::Stopped => PAINT_CANCELLED,
            TaskError::QueueFull => PAINT_BUSY,
            _ => PAINT_INTERNAL_ERROR,
        },
        e.to_string(),
    )
}
fn pool() -> ApiResult<&'static TaskPool> {
    static POOL: OnceLock<Result<TaskPool, ApiError>> = OnceLock::new();
    POOL.get_or_init(|| TaskPool::new(2, 32).map_err(task_error))
        .as_ref()
        .map_err(Clone::clone)
}
pub(crate) fn warm_pool() -> ApiResult<()> {
    pool().map(|_| ())
}
struct TicketState {
    task: Option<TaskTicket<ApiResult<Arc<BrushCatalog>>>>,
    result: Option<ApiResult<Arc<BrushCatalog>>>,
    recipe: Option<Recipe>,
}
#[derive(Clone)]
struct Recipe {
    support: BrushSupport,
    json: String,
    budget: usize,
    resources: Option<Arc<ResourceStore>>,
    anchors: Arc<Mutex<Vec<Arc<ValidatedSource>>>>,
    base: Option<Weak<CatalogTicket>>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BrushSupport {
    Legacy,
    Wet,
    Taper,
    WetDual,
    StrokeOutline,
    Groups,
}
impl BrushSupport {
    pub(crate) fn wet(self) -> bool {
        self != Self::Legacy
    }
    pub(crate) fn taper(self) -> bool {
        matches!(
            self,
            Self::Taper | Self::WetDual | Self::StrokeOutline | Self::Groups
        )
    }
    pub(crate) fn wet_dual(self) -> bool {
        matches!(self, Self::WetDual | Self::StrokeOutline | Self::Groups)
    }
    pub(crate) fn stroke_outline(self) -> bool {
        matches!(self, Self::StrokeOutline | Self::Groups)
    }
    pub(crate) fn groups(self) -> bool {
        self == Self::Groups
    }
}
impl Recipe {
    fn start(self) -> ApiResult<TaskTicket<ApiResult<Arc<BrushCatalog>>>> {
        pool()?
            .submit(Priority::Interactive, move |token| {
                if let Some(base) = self.base.as_ref().and_then(Weak::upgrade) {
                    match base.reselect(&self.json, self.support) {
                        Ok(Some((catalog, receipts))) => {
                            catalog.selected().settings().prepare_stamp();
                            let result = self.anchors.lock().map_err(|_| ApiError::internal()).map(
                                |mut held| {
                                    *held = receipts;
                                    Arc::new(catalog)
                                },
                            );
                            return Ok(result);
                        }
                        Err(error) => return Ok(Err(error)),
                        Ok(None) => {}
                    }
                }
                let result = match self.resources {
                    Some(resources) => resources.source_store().and_then(|sources| {
                        paint_io::brush_state::decode_captured(
                            self.json.as_bytes(),
                            self.budget,
                            &resources,
                            &sources,
                            &token,
                        )
                    }),
                    None => paint_io::brush_state::decode(self.json.as_bytes(), self.budget)
                        .map(|catalog| (catalog, Vec::new())),
                }
                .map_err(io_error)
                .and_then(|(catalog, receipts)| {
                    if !self.support.groups() && !catalog.organization().groups().is_empty() {
                        return Err(ApiError::new(
                            PAINT_UNSUPPORTED,
                            "brush groups require updated native entry",
                        ));
                    }
                    if !self.support.wet_dual()
                        && catalog.ids().iter().any(|id| {
                            catalog
                                .preset(id)
                                .is_some_and(|p| p.settings().wet.dual_color())
                        })
                    {
                        return Err(ApiError::new(
                            PAINT_UNSUPPORTED,
                            "wet dual color requires updated native entry",
                        ));
                    }
                    if !self.support.taper()
                        && catalog.ids().iter().any(|id| {
                            catalog
                                .preset(id)
                                .is_some_and(|p| p.settings().taper != Default::default())
                        })
                    {
                        return Err(ApiError::new(
                            PAINT_UNSUPPORTED,
                            "stroke taper requires updated native entry",
                        ));
                    }
                    if !self.support.wet()
                        && catalog.ids().iter().any(|id| {
                            catalog
                                .preset(id)
                                .is_some_and(|p| !p.settings().wet.is_default())
                        })
                    {
                        return Err(ApiError::new(
                            PAINT_UNSUPPORTED,
                            "wet preset requires updated native entry",
                        ));
                    }
                    if !self.support.stroke_outline()
                        && catalog.ids().iter().any(|id| {
                            catalog
                                .preset(id)
                                .is_some_and(|p| !p.settings().outline.is_default())
                        })
                    {
                        return Err(ApiError::new(
                            PAINT_UNSUPPORTED,
                            "stroke outline requires updated native entry",
                        ));
                    }
                    catalog.selected().settings().prepare_stamp();
                    *self.anchors.lock().map_err(|_| ApiError::internal())? = receipts;
                    Ok(Arc::new(catalog))
                });
                Ok(result)
            })
            .map_err(task_error)
    }
}
pub(crate) struct CatalogTicket {
    state: Mutex<TicketState>,
}
impl CatalogTicket {
    // Selection changes cannot alter compiled presets. Only a successful, still-resident
    // result with the same complete input and entry capability is eligible for reuse.
    fn reselect(
        &self,
        json: &str,
        support: BrushSupport,
    ) -> ApiResult<Option<(BrushCatalog, Vec<Arc<ValidatedSource>>)>> {
        let state = self.state.lock().map_err(|_| ApiError::internal())?;
        let (Some(Ok(snapshot)), Some(recipe)) = (&state.result, &state.recipe) else {
            return Ok(None);
        };
        if recipe.support != support {
            return Ok(None);
        }
        let snapshot = snapshot.clone();
        let recipe = recipe.clone();
        drop(state);
        let Some(catalog) = paint_io::brush_state::reselect_captured(
            recipe.json.as_bytes(),
            json.as_bytes(),
            &snapshot,
        )
        .map_err(io_error)?
        else {
            return Ok(None);
        };
        let receipts = recipe
            .anchors
            .lock()
            .map_err(|_| ApiError::internal())?
            .clone();
        Ok(Some((catalog, receipts)))
    }
    pub fn try_result(&self) -> ApiResult<Arc<BrushCatalog>> {
        let mut state = self.state.lock().map_err(|_| ApiError::internal())?;
        if state.result.is_none() && state.task.is_none() {
            state.task = Some(
                state
                    .recipe
                    .clone()
                    .ok_or_else(ApiError::internal)?
                    .start()?,
            );
        }
        if state.result.is_none() {
            if let Some(outcome) = state.task.as_ref().and_then(TaskTicket::try_take) {
                state.result = Some(outcome.map_err(task_error).and_then(|result| result));
                state.task = None;
            }
        }
        state
            .result
            .clone()
            .unwrap_or_else(|| Err(ApiError::new(PAINT_BUSY, "brush revision is preparing")))
    }
    pub fn wait(&self) -> ApiResult<Arc<BrushCatalog>> {
        loop {
            match self.try_result() {
                Err(e) if e.status == PAINT_BUSY => thread::sleep(Duration::from_millis(1)),
                result => return result,
            }
        }
    }
    fn source_receipts(&self) -> ApiResult<Vec<Arc<ValidatedSource>>> {
        let state = self.state.lock().map_err(|_| ApiError::internal())?;
        match &state.recipe {
            Some(recipe) => Ok(recipe
                .anchors
                .lock()
                .map_err(|_| ApiError::internal())?
                .clone()),
            None => Ok(Vec::new()),
        }
    }
    fn retire_image(&self) -> ApiResult<()> {
        let mut state = self.state.lock().map_err(|_| ApiError::internal())?;
        if state.result.is_none() {
            if let Some(outcome) = state.task.as_ref().and_then(TaskTicket::try_take) {
                state.result = Some(outcome.map_err(task_error).and_then(|result| result));
                state.task = None;
            }
        }
        if state.recipe.is_some()
            && state.result.as_ref().is_some_and(|result| {
                result.as_ref().is_ok_and(|catalog| {
                    Arc::strong_count(catalog) == 1
                        && catalog.ids().iter().any(|id| {
                            catalog.preset(id).is_some_and(|p| {
                                p.settings().mask.is_some()
                                    || p.settings().texture.resource().is_some()
                                    || p.settings().dual.secondary().mask().is_some()
                                    || p.settings().dual.secondary().texture().resource().is_some()
                                    || !p.settings().outline.is_default()
                                    || p.source_resource().is_some()
                            })
                        })
                })
            })
        {
            state.result = None;
            if let Some(recipe) = &state.recipe {
                recipe
                    .anchors
                    .lock()
                    .map_err(|_| ApiError::internal())?
                    .clear();
            }
        }
        Ok(())
    }
}
struct Records {
    next: u64,
    published: u64,
    entries: VecDeque<(u64, Arc<CatalogTicket>)>,
}
pub(crate) struct PreparedCatalog {
    current: Mutex<BrushCatalog>,
    current_receipts: Mutex<Vec<Arc<ValidatedSource>>>,
    records: Mutex<Records>,
    resources: Mutex<Option<Arc<ResourceStore>>>,
    imported: Mutex<Option<Vec<StoredMask>>>,
    imported_sources: Mutex<Option<Vec<Arc<ValidatedSource>>>>,
}
impl PreparedCatalog {
    pub fn new(catalog: BrushCatalog) -> Self {
        Self {
            current: Mutex::new(catalog),
            current_receipts: Mutex::new(Vec::new()),
            records: Mutex::new(Records {
                next: 1,
                published: 0,
                entries: VecDeque::new(),
            }),
            resources: Mutex::new(None),
            imported: Mutex::new(None),
            imported_sources: Mutex::new(None),
        }
    }
    pub fn submit(&self, json: String) -> ApiResult<u64> {
        self.submit_mode(json, BrushSupport::Legacy)
    }
    pub fn submit_wet(&self, json: String) -> ApiResult<u64> {
        self.submit_mode(json, BrushSupport::Wet)
    }
    pub fn submit_taper(&self, json: String) -> ApiResult<u64> {
        self.submit_mode(json, BrushSupport::Taper)
    }
    pub fn submit_wet_dual(&self, json: String) -> ApiResult<u64> {
        self.submit_mode(json, BrushSupport::WetDual)
    }
    pub fn submit_stroke_outline(&self, json: String) -> ApiResult<u64> {
        self.submit_mode(json, BrushSupport::StrokeOutline)
    }
    pub fn submit_groups(&self, json: String) -> ApiResult<u64> {
        self.submit_mode(json, BrushSupport::Groups)
    }
    fn submit_mode(&self, json: String, support: BrushSupport) -> ApiResult<u64> {
        let current = self.current.lock().map_err(|_| ApiError::internal())?;
        let budget = current.mask_budget();
        drop(current);
        self.retire_unused_images()?;
        let base = self
            .records
            .lock()
            .map_err(|_| ApiError::internal())?
            .entries
            .back()
            .map(|(_, ticket)| Arc::downgrade(ticket));
        let recipe = Recipe {
            support,
            json,
            budget,
            anchors: Arc::new(Mutex::new(Vec::new())),
            base,
            resources: self
                .resources
                .lock()
                .map_err(|_| ApiError::internal())?
                .clone(),
        };
        let task = recipe.clone().start()?;
        let ticket = Arc::new(CatalogTicket {
            state: Mutex::new(TicketState {
                task: Some(task),
                result: None,
                recipe: Some(recipe),
            }),
        });
        let mut records = self.records.lock().map_err(|_| ApiError::internal())?;
        let sequence = records.next;
        records.next += 1;
        records.entries.push_back((sequence, ticket));
        while records.entries.len() > 64 {
            records.entries.pop_front();
        }
        Ok(sequence)
    }
    pub fn ticket(&self, sequence: u64) -> ApiResult<Arc<CatalogTicket>> {
        self.records
            .lock()
            .map_err(|_| ApiError::internal())?
            .entries
            .iter()
            .find(|(seq, _)| *seq == sequence)
            .map(|(_, ticket)| ticket.clone())
            .ok_or_else(|| ApiError::new(PAINT_NOT_FOUND, "brush preparation record expired"))
    }
    fn retire_unused_images(&self) -> ApiResult<()> {
        let records = self.records.lock().map_err(|_| ApiError::internal())?;
        for (_, ticket) in records
            .entries
            .iter()
            .take(records.entries.len().saturating_sub(1))
        {
            if Arc::strong_count(ticket) == 1 {
                ticket.retire_image()?;
            }
        }
        Ok(())
    }
    pub fn bind_resources(&self, directory: PathBuf) -> ApiResult<()> {
        if let Some(store) = self
            .resources
            .lock()
            .map_err(|_| ApiError::internal())?
            .as_ref()
        {
            return if store.directory() == directory {
                Ok(())
            } else {
                Err(ApiError::new(
                    PAINT_BUSY,
                    "brush resources are already bound",
                ))
            };
        }
        let budget = self.current()?.mask_budget();
        let store = Arc::new(ResourceStore::open(directory, budget).map_err(io_error)?);
        self.share_resources(store)
    }
    pub fn share_resources(&self, store: Arc<ResourceStore>) -> ApiResult<()> {
        let mut resources = self.resources.lock().map_err(|_| ApiError::internal())?;
        if let Some(before) = resources.as_ref() {
            if !Arc::ptr_eq(before, &store) {
                return Err(ApiError::new(
                    PAINT_BUSY,
                    "brush resources are already bound",
                ));
            }
        }
        *resources = Some(store);
        Ok(())
    }
    pub fn resource_store(&self) -> ApiResult<Arc<ResourceStore>> {
        self.resources
            .lock()
            .map_err(|_| ApiError::internal())?
            .clone()
            .ok_or_else(|| ApiError::new(PAINT_NOT_FOUND, "brush resource directory not bound"))
    }
    pub fn import_file(
        &self,
        path: PathBuf,
        interpretation: Interpretation,
    ) -> ApiResult<StoredMask> {
        self.retire_unused_images()?;
        self.imported
            .lock()
            .map_err(|_| ApiError::internal())?
            .take();
        let resource = self
            .resource_store()?
            .import_file(
                &path,
                interpretation,
                &paint_task::CancellationToken::default(),
            )
            .map_err(io_error)?;
        *self.imported.lock().map_err(|_| ApiError::internal())? = Some(vec![resource.clone()]);
        Ok(resource)
    }
    pub fn import_bundle(&self, bundle: &paint_io::vbr_image::ImageBundle) -> ApiResult<()> {
        if bundle.assets().is_empty() && bundle.sources().is_empty() {
            return Ok(());
        }
        self.retire_unused_images()?;
        self.imported
            .lock()
            .map_err(|_| ApiError::internal())?
            .take();
        let store = self.resource_store()?;
        let token = paint_task::CancellationToken::default();
        self.imported_sources
            .lock()
            .map_err(|_| ApiError::internal())?
            .take();
        let mut imported = Vec::new();
        let needed = bundle
            .package
            .brushes
            .iter()
            .flat_map(|p| {
                p.tip_resource
                    .as_deref()
                    .into_iter()
                    .chain(p.texture.as_ref().and_then(|t| t.resource_id()))
                    .chain(p.dual_brush.as_ref().and_then(|d| d.resource_id()))
                    .chain(p.dual_brush.as_ref().and_then(|d| d.texture_resource_id()))
            })
            .collect::<std::collections::BTreeSet<_>>();
        for (id, asset) in bundle.assets() {
            let resource = store
                .put_verified(id, asset.bytes(), &token)
                .map_err(io_error)?;
            if needed.contains(id.as_str()) {
                imported.push(resource);
            }
        }
        let mut source_ids = std::collections::BTreeSet::new();
        for batch in bundle.sources() {
            source_ids.extend(
                store
                    .source_store()
                    .map_err(io_error)?
                    .save_batch(batch, &token)
                    .map_err(io_error)?,
            );
        }
        if !source_ids.is_empty() {
            let receipts = store
                .source_store()
                .map_err(io_error)?
                .resolve_references(&source_ids, &token)
                .map_err(io_error)?;
            *self
                .imported_sources
                .lock()
                .map_err(|_| ApiError::internal())? = Some(receipts);
        }
        *self.imported.lock().map_err(|_| ApiError::internal())? = Some(imported);
        Ok(())
    }
    pub fn import_abr(&self, batch: paint_io::abr_import::ImportBatch) -> ApiResult<()> {
        self.retire_unused_images()?;
        self.imported
            .lock()
            .map_err(|_| ApiError::internal())?
            .take();
        self.imported_sources
            .lock()
            .map_err(|_| ApiError::internal())?
            .take();
        let store = self.resource_store()?;
        let token = paint_task::CancellationToken::default();
        let presets = batch.persist(&store, &token).map_err(io_error)?;
        let ids = presets.iter().map(|p| p.source_id().to_owned()).collect();
        let receipts = store
            .source_store()
            .map_err(io_error)?
            .resolve_references(&ids, &token)
            .map_err(io_error)?;
        let mut masks = std::collections::BTreeMap::new();
        for preset in presets {
            if let Some(mask) = &preset.settings().mask {
                let id = mask
                    .resource_id()
                    .ok_or_else(ApiError::internal)?
                    .to_owned();
                masks.entry(id.clone()).or_insert(StoredMask {
                    id,
                    mask: mask.clone(),
                    source_depth: 8,
                });
            }
            if let Some(texture) = preset.settings().texture.resource() {
                let source = texture.source();
                let id = source
                    .resource_id()
                    .ok_or_else(ApiError::internal)?
                    .to_owned();
                masks.entry(id.clone()).or_insert(StoredMask {
                    id,
                    mask: source.clone(),
                    source_depth: 8,
                });
            }
        }
        *self.imported.lock().map_err(|_| ApiError::internal())? =
            Some(masks.into_values().collect());
        *self
            .imported_sources
            .lock()
            .map_err(|_| ApiError::internal())? = Some(receipts);
        Ok(())
    }
    fn adopt_imports(&self, snapshot: &BrushCatalog) -> ApiResult<()> {
        let mut source_handoff = self
            .imported_sources
            .lock()
            .map_err(|_| ApiError::internal())?;
        if source_handoff.as_ref().is_some_and(|sources| {
            sources.iter().all(|source| {
                snapshot.ids().iter().any(|id| {
                    snapshot
                        .preset(id)
                        .is_some_and(|p| p.source_resource() == Some(source.id()))
                })
            })
        }) {
            source_handoff.take();
        }
        let mut imported = self.imported.lock().map_err(|_| ApiError::internal())?;
        if imported.as_ref().is_some_and(|resources| {
            resources.iter().all(|resource| {
                snapshot.ids().iter().any(|id| {
                    snapshot.preset(id).is_some_and(|p| {
                        p.settings().mask.as_ref().and_then(|m| m.resource_id())
                            == Some(resource.id.as_str())
                            || p.settings()
                                .texture
                                .resource()
                                .and_then(|t| t.source().resource_id())
                                == Some(resource.id.as_str())
                            || p.settings()
                                .dual
                                .secondary()
                                .texture()
                                .resource()
                                .and_then(|t| t.source().resource_id())
                                == Some(resource.id.as_str())
                            || p.settings()
                                .dual
                                .secondary()
                                .mask()
                                .and_then(|m| m.resource_id())
                                == Some(resource.id.as_str())
                    })
                })
            })
        }) {
            imported.take();
        }
        Ok(())
    }
    fn publish_ready(&self) -> ApiResult<()> {
        let mut records = self.records.lock().map_err(|_| ApiError::internal())?;
        let Some((sequence, ticket)) = records.entries.back() else {
            return Ok(());
        };
        if *sequence <= records.published {
            return Ok(());
        }
        let sequence = *sequence;
        match ticket.try_result() {
            Ok(snapshot) => {
                let receipts = ticket.source_receipts()?;
                let mut held = self
                    .current_receipts
                    .lock()
                    .map_err(|_| ApiError::internal())?;
                self.current
                    .lock()
                    .map_err(|_| ApiError::internal())?
                    .replace_validated((*snapshot).clone());
                *held = receipts;
                self.adopt_imports(&snapshot)?;
                records.published = sequence;
            }
            Err(e) if e.status == PAINT_BUSY => {}
            Err(_) => {
                records.published = sequence;
            }
        }
        Ok(())
    }
    pub fn current(&self) -> ApiResult<MutexGuard<'_, BrushCatalog>> {
        self.publish_ready()?;
        self.current.lock().map_err(|_| ApiError::internal())
    }
    pub fn mutate<T>(&self, op: impl FnOnce(&mut BrushCatalog) -> ApiResult<T>) -> ApiResult<T> {
        let mut records = self.records.lock().map_err(|_| ApiError::internal())?;
        let mut current = self.current.lock().map_err(|_| ApiError::internal())?;
        if let Some((sequence, ticket)) = records.entries.back() {
            let sequence = *sequence;
            match ticket.try_result() {
                Ok(snapshot) => {
                    if sequence > records.published {
                        let receipts = ticket.source_receipts()?;
                        let mut held = self
                            .current_receipts
                            .lock()
                            .map_err(|_| ApiError::internal())?;
                        current.replace_validated((*snapshot).clone());
                        *held = receipts;
                        self.adopt_imports(&snapshot)?;
                        records.published = sequence;
                    }
                }
                Err(e) if e.status == PAINT_BUSY => return Err(e),
                Err(_) => records.published = sequence,
            }
        }
        op(&mut current)
    }
}
#[cfg(test)]
#[path = "../../../paint-io/tests/support/abr_fixture.rs"]
mod abr_fixture;
#[cfg(test)]
#[path = "brush_groups_package_tests.rs"]
mod groups_package_tests;
#[cfg(test)]
#[path = "brush_groups_preparation_tests.rs"]
mod groups_preparation_tests;
#[cfg(test)]
#[path = "brush_wet_dual_io_tests.rs"]
mod wet_dual_io_tests;
#[cfg(test)]
#[path = "tests/brush_preparation_tests.rs"]
mod tests;
