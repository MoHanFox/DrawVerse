//! One retained file result per session. Heavy snapshots/results stay on workers.
use crate::{
    api::*,
    error::{ApiError, ApiResult},
};
use paint_core::Document;
use paint_task::{CancellationToken, Priority, TaskError, TaskPool, TaskTicket};
use std::{
    mem::size_of,
    path::PathBuf,
    sync::{Arc, Mutex},
};
#[derive(Clone)]
pub(crate) struct Request {
    pub path: PathBuf,
    pub replay: Option<PathBuf>,
    pub kind: u32,
    pub format: u32,
    pub generation: u64,
    pub options: paint_io::ExportOptions,
}
pub(crate) struct FileState {
    pub info: PaintFileJobInfo,
    pub message: String,
    pub cancel: CancellationToken,
}
impl Default for FileState {
    fn default() -> Self {
        Self {
            info: PaintFileJobInfo {
                struct_size: size_of::<PaintFileJobInfo>() as u32,
                ..Default::default()
            },
            message: String::new(),
            cancel: CancellationToken::default(),
        }
    }
}
impl FileState {
    pub fn reserve(&mut self, request: &Request) -> ApiResult<u64> {
        if matches!(self.info.state, PAINT_FILE_QUEUED | PAINT_FILE_RUNNING) {
            return Err(ApiError::new(
                PAINT_BUSY,
                "a file operation is already pending",
            ));
        }
        let id = self
            .info
            .job_id
            .checked_add(1)
            .ok_or_else(ApiError::internal)?;
        self.info = PaintFileJobInfo {
            struct_size: size_of::<PaintFileJobInfo>() as u32,
            state: PAINT_FILE_QUEUED,
            job_id: id,
            source_generation: request.generation,
            kind: request.kind,
            format: request.format,
            ..Default::default()
        };
        self.message.clear();
        self.cancel = CancellationToken::default();
        Ok(id)
    }
    pub fn finish(&mut self, error: Option<ApiError>, generation: u64, revision: u64) {
        self.info.result_generation = generation;
        self.info.result_revision = revision;
        if let Some(error) = error {
            self.info.status = error.status;
            self.message = error.message;
            self.info.state = if error.status == PAINT_CANCELLED {
                PAINT_FILE_CANCELLED
            } else {
                PAINT_FILE_FAILED
            };
        } else {
            self.info.status = PAINT_OK;
            self.info.state = PAINT_FILE_SUCCEEDED;
        }
    }
}
enum Outcome {
    Opened(Box<Document>, paint_io::Format),
    Saved,
    Placed(paint_core::Layer, u32, u32, String),
}
struct Job {
    ticket: TaskTicket<ApiResult<Outcome>>,
    generation: u64,
    revision: u64,
    format: u32,
}
pub(crate) struct FileService {
    pub state: Arc<Mutex<FileState>>,
    pub pool: Arc<TaskPool>,
    job: Option<Job>,
}
impl FileService {
    /// Actor-owned work only; a later reserved request must not overtake FIFO commands.
    pub fn running(&self) -> bool {
        self.job.is_some()
    }
    pub fn new(state: Arc<Mutex<FileState>>, pool: Arc<TaskPool>) -> Self {
        Self {
            state,
            pool,
            job: None,
        }
    }
    pub fn start(&mut self, request: Request, doc: &Document, generation: u64) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let fail = if state.cancel.is_cancelled() {
            Some(ApiError::new(PAINT_CANCELLED, "file operation cancelled"))
        } else if request.generation != generation
            || doc.stroke_active()
            || doc.liquify_active()
            || doc.transform_active()
        {
            Some(ApiError::new(
                PAINT_BUSY,
                "document changed or a stroke is active",
            ))
        } else {
            None
        };
        if let Some(error) = fail {
            state.finish(Some(error), generation, doc.revision());
            return;
        }
        state.info.state = PAINT_FILE_RUNNING;
        state.info.source_revision = doc.revision();
        let cancel = state.cancel.clone();
        let snapshot = doc.snapshot();
        let document_options = doc.document_options();
        let storage = doc.storage();
        let active = doc.active_layer();
        let revision = doc.revision();
        let format = request.format;
        let result = self.pool.submit(Priority::Normal, move |_| {
            Ok(if request.kind == PAINT_FILE_OPEN {
                paint_io::load_with_storage(&request.path, &cancel, document_options, storage)
                    .and_then(|(doc, format)| {
                        if format==paint_io::Format::OpenRaster {
                            if let Some(dir)=request.replay.as_deref(){
                                paint_io::extract_replay(&request.path,dir,&cancel)?;
                            }
                        }
                        Ok((doc,format))
                    })
                    .map(|(doc, format)| Outcome::Opened(Box::new(doc), format))
                    .map_err(io_error)
            } else if request.kind == PAINT_FILE_PLACE {
                let name = request
                    .path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("置入图片")
                    .to_owned();
                paint_io::load_with_storage(&request.path, &cancel, document_options, storage)
                    .map_err(io_error)
                    .and_then(|(d, format)| {
                        if matches!(format,paint_io::Format::OpenRaster | paint_io::Format::Psd) {
                            return Err(ApiError::new(
                                PAINT_UNSUPPORTED,
                                "place a PNG/JPEG/WebP image",
                            ));
                        }
                        let (w, h) = d.dimensions();
                        Ok(Outcome::Placed(d.layers()[0].clone(), w, h, name))
                    })
            } else {
                paint_io::save_with_replay(&request.path, &snapshot, active, request.options, &cancel,request.replay.as_deref())
                    .map(|()| Outcome::Saved)
                    .map_err(io_error)
            })
        });
        match result {
            Ok(ticket) => {
                self.job = Some(Job {
                    ticket,
                    generation,
                    revision,
                    format,
                })
            }
            Err(e) => state.finish(
                Some(ApiError::new(PAINT_INTERNAL_ERROR, e.to_string())),
                generation,
                revision,
            ),
        }
    }
    /// Return (new document, clear modified), after checking the captured edit generation.
    pub fn poll(
        &mut self,
        generation: u64,
        revision: u64,
        stroke_active: bool,
        document: Option<&mut Document>,
    ) -> Option<(Option<Document>, bool)> {
        let result = self.job.as_ref()?.ticket.try_take()?;
        let job = self.job.take().unwrap();
        let result = result.unwrap_or_else(|e| {
            Err(ApiError::new(
                if e == TaskError::Cancelled {
                    PAINT_CANCELLED
                } else {
                    PAINT_INTERNAL_ERROR
                },
                e.to_string(),
            ))
        });
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        match result {
            Ok(Outcome::Placed(layer, w, h, name))
                if job.generation == generation
                    && job.revision == revision
                    && !stroke_active
                    && !state.cancel.is_cancelled() =>
            {
                let Some(document) = document else {
                    state.finish(Some(ApiError::internal()), generation, revision);
                    return None;
                };
                match document.place_image(layer, w, h, name) {
                    Ok(_) => {
                        state.finish(None, generation, document.revision());
                        Some((None, false))
                    }
                    Err(e) => {
                        state.finish(Some(e.into()), generation, revision);
                        None
                    }
                }
            }
            Ok(Outcome::Placed(..)) => {
                state.finish(
                    Some(ApiError::new(
                        PAINT_BUSY,
                        "document changed during placement",
                    )),
                    generation,
                    revision,
                );
                None
            }
            Ok(Outcome::Opened(doc, format))
                if job.generation == generation && job.revision == revision && !stroke_active =>
            {
                state.info.format = match format {
                    paint_io::Format::Psd => PAINT_FILE_PSD,
                    paint_io::Format::Png => PAINT_FILE_PNG,
                    paint_io::Format::Jpeg => PAINT_FILE_JPEG,
                    paint_io::Format::WebP => PAINT_FILE_WEBP,
                    paint_io::Format::OpenRaster => PAINT_FILE_OPENRASTER,
                };
                state.finish(None, generation + 1, doc.revision());
                Some((Some(*doc), true))
            }
            Ok(Outcome::Opened(..)) => {
                state.finish(
                    Some(ApiError::new(
                        PAINT_BUSY,
                        "document was edited during open; original document retained",
                    )),
                    generation,
                    revision,
                );
                None
            }
            Ok(Outcome::Saved) => {
                state.finish(None, job.generation, job.revision);
                Some((
                    None,
                    matches!(job.format, PAINT_FILE_OPENRASTER | PAINT_FILE_PSD)
                        && job.generation == generation
                        && job.revision == revision
                        && !stroke_active,
                ))
            }
            Err(error) => {
                state.finish(Some(error), generation, revision);
                None
            }
        }
    }
}
pub(crate) fn io_error(error: paint_io::Error) -> ApiError {
    let status = match &error {
        paint_io::Error::Io(_) => PAINT_IO_ERROR,
        paint_io::Error::Unsupported(_) => PAINT_UNSUPPORTED,
        paint_io::Error::Limit(_) => PAINT_LIMIT_EXCEEDED,
        paint_io::Error::Cancelled => PAINT_CANCELLED,
        paint_io::Error::Core(e) => return e.clone().into(),
        _ => PAINT_INVALID_ARGUMENT,
    };
    ApiError::new(status, error.to_string())
}

#[cfg(test)]
#[path = "tests/file_job_tests.rs"]
mod tests;
