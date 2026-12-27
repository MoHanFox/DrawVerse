//! Optional computation accounting; independent readers never borrow a Document.
use super::*;
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum ComputationPhase {
    #[default]
    Preparing = 0,
    Resampling = 1,
    Selection = 2,
    Comparing = 3,
    History = 4,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ComputationSnapshot {
    pub phase: ComputationPhase,
    pub stage: u64,
    pub completed: u64,
    /// Zero denotes unknown work, never an estimated total.
    pub total: u64,
}
#[derive(Debug, Default)]
pub struct ComputationProgress {
    state: Mutex<ComputationSnapshot>,
}
impl ComputationProgress {
    pub fn snapshot(&self) -> ComputationSnapshot {
        *self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub(crate) fn stage(&self, phase: ComputationPhase, total: usize) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        *state = ComputationSnapshot {
            phase,
            stage: state.stage.saturating_add(1),
            completed: 0,
            total: total as u64,
        };
    }
    pub(crate) fn advance(&self, count: usize) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.completed = state
            .completed
            .saturating_add(count as u64)
            .min(state.total);
    }
}
impl Document {
    /// Attach only while executing one exclusive task; progress is not document state.
    pub fn set_computation_progress(
        &mut self,
        progress: Option<Arc<ComputationProgress>>,
    ) -> Option<Arc<ComputationProgress>> {
        std::mem::replace(&mut self.computation_progress, progress)
    }
    pub(super) fn progress_stage(&self, phase: ComputationPhase, total: usize) {
        if let Some(progress) = &self.computation_progress {
            progress.stage(phase, total);
        }
    }
    pub(super) fn progress_advance(&self, count: usize) {
        if let Some(progress) = &self.computation_progress {
            progress.advance(count);
        }
    }
}

#[cfg(test)]
#[path = "tests/progress_tests.rs"]
mod tests;
