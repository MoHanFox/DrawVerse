use super::*;
fn pixels(d: &Document) -> Vec<Pixel> {
    (0..d.height)
        .flat_map(|y| (0..d.width).map(move |x| d.pixel(x, y)))
        .collect()
}
#[test]
fn selected_copy_clear_offsets_feather_inverse_and_history_are_exact() {
    for feather in [0., 5.] {
        for inverted in [false, true] {
            for offset in [0, -7] {
                let mut d = Document::new(130, 96).unwrap();
                d.initialize_white_background().unwrap();
                d.layers[0].appearance.offset_x = offset;
                let id = d.layers[0].id;
                let mut shape = crate::SelectionShape::geometry(
                    crate::SelectionKind::Rectangle,
                    23.,
                    17.,
                    38.,
                    31.,
                    true,
                );
                shape.feather = feather;
                d.selection = crate::Selection::default()
                    .apply(shape, crate::SelectionOperation::Replace, 130, 96)
                    .unwrap();
                if inverted {
                    d.selection = d.selection.inverted(d.width, d.height).unwrap();
                }
                let selection = d.selection.clone();
                let original = pixels(&d);
                let revision = d.revision();
                let depth = d.history_depth();
                let bytes = d.copy_selected_pixels(&[id]).unwrap();
                assert_eq!(d.revision(), revision);
                let mut pasted = Document::new(130, 96).unwrap();
                pasted.paste_layers(&bytes, 1).unwrap();
                assert!(d.clear_selected_pixels(&[id]).unwrap());
                assert_eq!(d.layers.len(), 1);
                assert_eq!(d.selection, selection);
                assert_eq!(d.history_depth().0, depth.0 + 1);
                for y in 0..96 {
                    for x in 0..130 {
                        let coverage = selection.coverage(x as f64 + 0.5, y as f64 + 0.5);
                        let p = original[(y * 130 + x) as usize];
                        assert_eq!(pasted.pixel(x, y), p.scaled(coverage), "copy {x},{y}");
                        assert_eq!(d.pixel(x, y), p.scaled(1. - coverage), "clear {x},{y}");
                    }
                }
                let cleared = pixels(&d);
                d.undo().unwrap();
                assert_eq!(pixels(&d), original);
                assert_eq!(d.selection, selection);
                d.redo().unwrap();
                assert_eq!(pixels(&d), cleared);
            }
        }
    }
}
#[test]
fn selected_group_clear_retains_mask_and_placed_clear_undo_restores_source() {
    let mut d = Document::new(128, 128).unwrap();
    d.initialize_white_background().unwrap();
    let group = d.group_layer(1, "group").unwrap();
    let mask = d.add_mask(1).unwrap();
    let original_mask = d.layer(mask).unwrap().clone();
    d.selection = crate::Selection::default()
        .apply(
            crate::SelectionShape::geometry(
                crate::SelectionKind::Rectangle,
                16.,
                16.,
                32.,
                32.,
                false,
            ),
            crate::SelectionOperation::Replace,
            128,
            128,
        )
        .unwrap();
    let count = d.layers.len();
    let bytes = d.copy_selected_pixels(&[group]).unwrap();
    let mut pasted = Document::new(128, 128).unwrap();
    pasted.paste_layers(&bytes, 1).unwrap();
    assert_eq!(pasted.pixel(32, 32), Pixel::WHITE);
    assert_eq!(pasted.pixel(96, 96), Pixel::TRANSPARENT);
    assert!(d.clear_selected_pixels(&[group]).unwrap());
    assert_eq!(d.layers.len(), count);
    assert_eq!(d.pixel(32, 32), Pixel::TRANSPARENT);
    assert_eq!(d.pixel(96, 96), Pixel::WHITE);
    assert_eq!(d.layer(mask).unwrap().white, original_mask.white);
    assert_eq!(
        d.layer(mask).unwrap().canvas_pixel(32, 32).unwrap(),
        original_mask.canvas_pixel(32, 32).unwrap()
    );
    d.undo().unwrap();
    let id = d
        .place_image(d.layer(1).unwrap().clone(), 128, 128, "placed".into())
        .unwrap();
    d.commit_transform().unwrap();
    let source = d.layer(id).unwrap().placed.clone().unwrap();
    assert!(d.clear_selected_pixels(&[id]).unwrap());
    assert!(d.layer(id).unwrap().placed.is_none());
    assert_eq!(
        d.layer(id).unwrap().canvas_pixel(32, 32).unwrap(),
        Pixel::TRANSPARENT
    );
    d.undo().unwrap();
    assert!(Arc::ptr_eq(
        d.layer(id).unwrap().placed.as_ref().unwrap(),
        &source
    ));
    assert_eq!(
        d.layer(id).unwrap().canvas_pixel(32, 32).unwrap(),
        Pixel::WHITE
    );
}
#[test]
fn selected_clear_noop_and_failure_do_not_publish() {
    let mut d = Document::with_options(
        128,
        128,
        DocumentOptions {
            max_document_tiles: 1,
            ..Default::default()
        },
    )
    .unwrap();
    d.initialize_white_background().unwrap();
    d.selection = crate::Selection::all(128, 128);
    for lock in [crate::LOCK_ALL, crate::LOCK_TRANSPARENCY] {
        d.layers[0].appearance.locks = lock;
        assert!(d.clear_selected_pixels(&[1]).is_err());
    }
    d.layers[0].appearance.locks = 0;
    let before = pixels(&d);
    let revision = d.revision();
    let depth = d.history_depth();
    assert!(d.clear_selected_pixels(&[1]).is_err());
    assert_eq!(pixels(&d), before);
    assert_eq!(d.revision(), revision);
    assert_eq!(d.history_depth(), depth);
    d.selection = crate::Selection::default()
        .apply(
            crate::SelectionShape::geometry(
                crate::SelectionKind::Rectangle,
                300.,
                300.,
                2.,
                2.,
                false,
            ),
            crate::SelectionOperation::Replace,
            128,
            128,
        )
        .unwrap();
    assert!(!d.clear_selected_pixels(&[1]).unwrap());
    assert_eq!(d.revision(), revision);
    assert_eq!(d.history_depth(), depth);
}
