use super::*;
use crate::{BrushDynamics, BrushTip, DualBrush, DualMode, ScatterDynamics, SecondaryTip};
fn definition() -> BrushDefinition {
    let tip = BrushTip {
        pressure_size: false,
        pressure_flow: false,
        ..Default::default()
    };
    BrushDefinition {
        brush: Brush {
            radius: 8.,
            opacity: 0.4,
            ..Default::default()
        },
        tip,
        dual: DualBrush::new(
            true,
            DualMode::Multiply,
            SecondaryTip::new(
                3.,
                tip,
                None,
                BrushDynamics {
                    scatter: ScatterDynamics::new(true, 0.5, true, 3, 0.5, 31).unwrap(),
                    ..Default::default()
                },
            )
            .unwrap()
            .with_spacing(0.13)
            .unwrap(),
        ),
        ..Default::default()
    }
}
#[test]
fn secondary_sequence_and_field_do_not_follow_primary_spacing_or_scatter() {
    let mut a = Document::new(96, 64).unwrap();
    let mut b = Document::new(96, 64).unwrap();
    let mut fine = definition();
    fine.brush.spacing = 0.02;
    let mut coarse = fine.clone();
    coarse.brush.spacing = 1.;
    coarse.dynamics.scatter = ScatterDynamics::new(true, 0.5, true, 5, 0.5, 3).unwrap();
    a.begin_brush_stroke(fine, InputPoint::new(16.5, 32.5, 1.))
        .unwrap();
    b.begin_brush_stroke(coarse, InputPoint::new(16.5, 32.5, 1.))
        .unwrap();
    a.stroke_to(InputPoint::new(70.5, 32.5, 1.)).unwrap();
    b.stroke_to(InputPoint::new(70.5, 32.5, 1.)).unwrap();
    let left = a.stroke.as_ref().unwrap();
    let right = b.stroke.as_ref().unwrap();
    assert_eq!(left.dual_index, right.dual_index);
    assert!(left.dual_index > 50);
    assert_ne!(left.random_index, right.random_index);
    assert_eq!(left.dual_coverage.len(), right.dual_coverage.len());
    for (coord, tile) in &left.dual_coverage {
        assert_eq!(
            tile.try_pixels().unwrap(),
            right.dual_coverage[coord].try_pixels().unwrap()
        );
    }
    let weak = Arc::downgrade(left.dual_coverage.values().next().unwrap());
    a.end_stroke().unwrap();
    assert!(weak.upgrade().is_none());
    assert!(a.stroke.is_none());
    b.cancel_stroke().unwrap();
    assert_eq!(b.tile_count(), 0);
}
#[test]
fn secondary_paging_failure_rolls_back_pixels_history_and_field() {
    let mut doc = Document::with_options(
        128,
        64,
        DocumentOptions {
            max_resident_tiles: 1,
            ..Default::default()
        },
    )
    .unwrap();
    let history = doc.history_depth();
    doc.begin_brush_stroke(definition(), InputPoint::new(32.5, 32.5, 1.))
        .unwrap();
    crate::page_pool::fail_writes_for_test(true);
    let result = doc.stroke_to(InputPoint::new(96.5, 32.5, 1.));
    crate::page_pool::fail_writes_for_test(false);
    assert!(matches!(result, Err(Error::Storage(_))));
    assert!(doc.stroke.is_none());
    assert_eq!(doc.tile_count(), 0);
    assert_eq!(doc.history_depth(), history);
    doc.begin_brush_stroke(definition(), InputPoint::new(32.5, 32.5, 1.))
        .unwrap();
    doc.end_stroke().unwrap();
    assert_eq!(doc.history_depth().0, history.0 + 1);
}
