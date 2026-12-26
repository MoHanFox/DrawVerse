use super::*;
fn fixture() -> Document {
    let mut d = Document::new(64, 48).unwrap();
    d.selection = crate::Selection::default()
        .apply(
            crate::SelectionShape::geometry(
                crate::SelectionKind::Rectangle,
                12.,
                10.,
                24.,
                20.,
                false,
            ),
            crate::SelectionOperation::Replace,
            64,
            48,
        )
        .unwrap();
    d
}
fn pixels(d: &Document) -> Vec<Pixel> {
    (0..d.height)
        .flat_map(|y| (0..d.width).map(move |x| d.pixel(x, y)))
        .collect()
}
#[test]
fn selection_actions_fill_stroke_offsets_opacity_and_single_history() {
    for kind in [3, 4] {
        let mut d = fixture();
        d.layers[0].appearance.offset_x = -5;
        d.layers[0].appearance.offset_y = 3;
        let depth = d.history_depth().0;
        let original = pixels(&d);
        let selection = d.selection.clone();
        d.edit_selected_pixels(kind, 3., [1., 0., 0., 0.5]).unwrap();
        assert_eq!(d.history_depth().0, depth + 1);
        assert_eq!(d.pixel(12, 10).alpha(), 0.5);
        assert_eq!(d.pixel(11, 10).alpha(), 0.);
        assert_eq!(d.pixel(20, 18).alpha(), if kind == 3 { 0.5 } else { 0. });
        assert_eq!(d.selection, selection);
        let result = pixels(&d);
        d.undo().unwrap();
        assert_eq!(pixels(&d), original);
        d.redo().unwrap();
        assert_eq!(pixels(&d), result);
    }
}
#[test]
fn stroke_positions_change_only_the_requested_side_and_restore() {
    for kind in [4, 5, 6] {
        let mut d = fixture();
        let before = pixels(&d);
        d.edit_selected_pixels(kind, 4., [1., 0., 0., 1.]).unwrap();
        assert_eq!(d.pixel(10, 18).alpha(), if kind == 4 { 0. } else { 1. });
        assert_eq!(d.pixel(13, 18).alpha(), if kind == 5 { 0. } else { 1. });
        assert_eq!(d.pixel(8, 18).alpha(), if kind == 5 { 1. } else { 0. });
        assert_eq!(d.pixel(15, 18).alpha(), if kind == 4 { 1. } else { 0. });
        assert_eq!(d.pixel(22, 18).alpha(), 0.);
        let after = pixels(&d);
        d.undo().unwrap();
        assert_eq!(pixels(&d), before);
        d.redo().unwrap();
        assert_eq!(pixels(&d), after);
    }
}
#[test]
fn selection_actions_copy_cut_selected_coverage_one_history_and_repeated_travel() {
    for kind in [1, 2] {
        let mut d = fixture();
        d.initialize_white_background().unwrap();
        d.layers[0].appearance.offset_x = -4;
        let mut shape = crate::SelectionShape::geometry(
            crate::SelectionKind::Ellipse,
            12.,
            10.,
            24.,
            20.,
            true,
        );
        shape.feather = 3.;
        d.selection = crate::Selection::default()
            .apply(shape, crate::SelectionOperation::Replace, 64, 48)
            .unwrap();
        let source = d.layers[0].clone();
        let original = pixels(&d);
        let depth = d.history_depth().0;
        d.edit_selected_pixels(kind, 0., [0.; 4]).unwrap();
        assert_eq!(d.layers.len(), 2);
        assert_eq!(d.history_depth().0, depth + 1);
        let copy = d.layers[1].clone();
        let cleared = d.layers[0].clone();
        for y in 0..48 {
            for x in 0..64 {
                let alpha = d.selection.coverage(x as f64 + 0.5, y as f64 + 0.5);
                let old = source.canvas_pixel(x, y).unwrap();
                assert_eq!(copy.canvas_pixel(x, y).unwrap(), old.scaled(alpha));
                assert_eq!(
                    cleared.canvas_pixel(x, y).unwrap(),
                    old.scaled(if kind == 2 { 1. - alpha } else { 1. })
                );
            }
        }
        let result = pixels(&d);
        for _ in 0..3 {
            d.undo().unwrap();
            assert_eq!(d.layers.len(), 1);
            assert_eq!(pixels(&d), original);
            d.redo().unwrap();
            assert_eq!(d.layers.len(), 2);
            assert_eq!(pixels(&d), result);
        }
    }
}
#[test]
fn selection_actions_feather_composite_with_hole_and_cancel_no_mutation() {
    let mut d = fixture();
    let hole = crate::SelectionShape::geometry(
        crate::SelectionKind::Rectangle,
        20.,
        16.,
        8.,
        8.,
        false,
    );
    d.selection = d
        .selection
        .apply(hole, crate::SelectionOperation::Subtract, 64, 48)
        .unwrap();
    let before = d.selection.clone();
    let original = pixels(&d);
    let depth = d.history_depth().0;
    d.edit_selected_pixels(0, 3., [0.; 4]).unwrap();
    let after = d.selection.clone();
    assert!(after.coverage(11.5, 15.5) > 0.);
    assert!(after.coverage(12.5, 15.5) < 1.);
    assert!(after.coverage(23.5, 19.5) < after.coverage(16.5, 19.5));
    assert_eq!(pixels(&d), original);
    assert_eq!(d.history_depth().0, depth + 1);
    d.undo().unwrap();
    assert_eq!(d.selection, before);
    d.redo().unwrap();
    assert_eq!(d.selection, after);
    let revision = d.revision();
    for (kind, amount) in [(7, 0.), (0, f64::NAN), (4, 1001.)] {
        assert!(d.edit_selected_pixels(kind, amount, [0.; 4]).is_err());
        assert_eq!(d.revision(), revision);
    }
}
#[test]
fn selection_actions_lock_and_budget_failure_are_atomic() {
    let mut d = fixture();
    d.layers[0].appearance.locks = crate::LOCK_ALL;
    let revision = d.revision();
    let depth = d.history_depth();
    assert!(d.edit_selected_pixels(2, 0., [0.; 4]).is_err());
    assert_eq!(d.revision(), revision);
    assert_eq!(d.history_depth(), depth);
    assert_eq!(d.layers.len(), 1);
    d.layers[0].appearance.locks = 0;
    d.options.max_document_tiles = 0;
    assert!(d.edit_selected_pixels(3, 0., [1.; 4]).is_err());
    assert_eq!(d.revision(), revision);
    assert_eq!(d.history_depth(), depth);
}
#[test]
fn selection_actions_added_layers_restore_from_cold_and_encoded_history() {
    let layer_pixels = |d: &Document| {
        d.layers
            .iter()
            .map(|l| {
                (0..128)
                    .flat_map(|y| l.read_canvas_row(0, y, 128).unwrap())
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    };
    for resident in [1, 16] {
        for budget in [1024, 2 * TILE_BYTES + 256] {
            for kind in [1, 2] {
                let mut d = super::super::liquify_result_history_tests::document(resident);
                d.options.max_history_bytes = budget;
                d.selection = crate::Selection::all(128, 128);
                let original = layer_pixels(&d);
                d.edit_selected_pixels(kind, 0., [0.; 4]).unwrap();
                let result = layer_pixels(&d);
                if budget == 1024 {
                    assert!(matches!(
                        d.history.undo.back(),
                        Some(StoredCommand::Encoded(..))
                    ));
                } else {
                    assert!(matches!(
                        d.history.undo.back(),
                        Some(StoredCommand::Paged(..))
                    ));
                }
                for _ in 0..3 {
                    d.undo().unwrap();
                    assert_eq!(d.layers.len(), 1);
                    assert_eq!(layer_pixels(&d), original);
                    d.redo().unwrap();
                    assert_eq!(d.layers.len(), 2);
                    assert_eq!(layer_pixels(&d), result);
                }
                d.trim_storage().unwrap();
                assert!(d.storage_stats().resident_tiles <= resident);
            }
        }
    }
}
#[test]
fn selection_actions_distance_is_euclidean_and_blur_zero_padded() {
    assert_eq!(
        distance_line(&[0., 1e12, 1e12, 1e12, 0.]),
        vec![0., 1., 4., 1., 0.]
    );
    let blurred = blur_axis(&[0., 0., 1., 0., 0.], 5, 1, 1, false);
    assert_eq!(blurred, vec![0., 1. / 3., 1. / 3., 1. / 3., 0.]);
}
