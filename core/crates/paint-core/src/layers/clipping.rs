//! Clipping-mask coherence.
//!
//! A clipped layer is only meaningful while the nearest non-mask sibling below it, in the same
//! parent, is itself unclipped: that sibling is its base. Moving, deleting or toggling one layer can
//! therefore orphan clipped layers above it. Rather than leaving those layers in a state where the
//! compositor silently ignores them, the document repairs the chain and reports what it unclipped.

use crate::{Document, Layer};
use std::collections::BTreeMap;

pub(crate) fn bases(layers: &[Layer]) -> BTreeMap<u64, u64> {
    let mut siblings = BTreeMap::new();
    let mut result = BTreeMap::new();
    for layer in layers.iter().filter(|layer| !layer.mask) {
        if layer.clipped {
            result.insert(layer.id, siblings.get(&layer.parent).copied().unwrap_or(0));
        } else {
            siblings.insert(layer.parent, layer.id);
        }
    }
    result
}

/// Compare both stacks before releasing anything: an orphan cannot become another clip's base
/// merely because it was visited first. Reordering must not silently adopt an unrelated base.
pub(crate) fn repair_changed_bases(before: &[Layer], after: &[Layer]) -> (Vec<Layer>, Vec<u64>) {
    let old = bases(before);
    let new = bases(after);
    let mut nodes = after.to_vec();
    let mut released = Vec::new();
    for node in &mut nodes {
        if node.clipped
            && old
                .get(&node.id)
                .is_some_and(|base| new.get(&node.id) != Some(base))
        {
            node.clipped = false;
            released.push(node.id);
        }
    }
    let (nodes, orphans) = repair(&nodes);
    released.extend(orphans);
    (nodes, released)
}

/// Unclip every orphaned clipped layer. `layers` is the candidate new stack, so the pass can run
/// before the change is committed and the whole repair still lands as one history entry.
pub(crate) fn repair(layers: &[Layer]) -> (Vec<Layer>, Vec<u64>) {
    let mut nodes = layers.to_vec();
    let mut repaired = Vec::new();
    // 0 means "no unclipped sibling seen yet for this parent", which is also the implicit root id;
    // the background is never a base, so both cases behave the same.
    let mut base: std::collections::BTreeMap<u64, u64> = std::collections::BTreeMap::new();
    for node in &mut nodes {
        if node.mask {
            continue;
        }
        let seen = base.get(&node.parent).copied().unwrap_or(0);
        if node.clipped {
            if seen == 0 {
                // No unclipped sibling below: the clip has no base left and cannot be honoured.
                node.clipped = false;
                repaired.push(node.id);
            }
        } else {
            base.insert(node.parent, node.id);
        }
    }
    (nodes, repaired)
}

impl Document {
    /// Repair orphaned clips after a structural change and record one history entry describing it.
    /// Clips keep their flag only while their original same-parent base remains below them.
    pub(crate) fn commit_repaired_structure(&mut self, nodes: Vec<Layer>) -> crate::Result<()> {
        let (nodes, repaired) = repair_changed_bases(&self.structure(), &nodes);
        if repaired.is_empty() {
            return self.commit_structure(nodes);
        }
        // Same transaction as commit_structure, only the history label differs so the undo list
        // explains that clips were released.
        self.commit_structure_entry(nodes, crate::HistoryAction::ReleaseClipping)
    }
}

#[cfg(test)]
#[path = "tests/clipping_tests.rs"]
mod tests;
