use super::*;
use crate::{HistoryAction, Selection, SelectionOperation};

fn selected(doc: &Document, id: u64) -> Selection {
    doc.selection()
        .apply(
            doc.layer_alpha_shape(id).unwrap(),
            SelectionOperation::Replace,
            doc.width,
            doc.height,
        )
        .unwrap()
}

#[test]
fn layer_alpha_uses_raw_coverage_offsets_and_atomic_history() {
    let mut doc = Document::new(96, 64).unwrap();
    let id = doc.active_layer();
    let layer = &mut doc.layers[0];
    layer.white = (0, 0);
    layer.properties.visible = false;
    layer.properties.opacity = 0.1;
    layer.appearance.fill = 0.2;
    layer.appearance.locks = crate::LOCK_ALL;
    layer.appearance.offset_x = -1;
    layer.appearance.offset_y = 3;
    let mut pixels = vec![Pixel::TRANSPARENT; 4096];
    pixels[0] = Pixel::WHITE; // clipped off the document
    pixels[1] = Pixel::from_straight([1., 0., 0., 0.5]).unwrap();
    pixels[3] = Pixel::WHITE; // transparent hole between the samples
    layer.tiles.insert(
        TileCoord { x: 0, y: 0 },
        Arc::new(Tile::from_pixels(pixels).unwrap()),
    );
    let before = doc.selection().clone();
    let next = selected(&doc, id);
    assert!((next.coverage(0.5, 3.5) - 128. / 255.).abs() < 1e-6);
    assert_eq!(next.coverage(1.5, 3.5), 0.);
    assert_eq!(next.coverage(2.5, 3.5), 1.);
    assert_eq!(next.coverage(0.5, 2.5), 0.);
    let depth = doc.history_depth();
    doc.set_selection_with_action(next.clone(), HistoryAction::Selection)
        .unwrap();
    assert_eq!(doc.history_depth().0, depth.0 + 1);
    assert_eq!(doc.active_layer(), id);
    doc.undo().unwrap();
    assert_eq!(doc.selection().to_text(), before.to_text());
    doc.redo().unwrap();
    assert_eq!(doc.selection().to_text(), next.to_text());
    let revision = doc.revision();
    assert!(doc.layer_alpha_shape(999).is_err());
    assert_eq!(doc.revision(), revision);
}

#[test]
fn layer_alpha_empty_and_large_implicit_white_keep_distinct_selection() {
    let mut doc = Document::new(9000, 9000).unwrap();
    let id = doc.active_layer();
    doc.layers[0].white = (9000, 9000);
    let shape = doc.layer_alpha_shape(id).unwrap();
    assert_eq!(shape.kind, SelectionKind::Rectangle);
    assert_eq!(shape.width, 9000.);
    let empty = doc.add_layer("empty").unwrap();
    let selection = selected(&doc, empty);
    assert!(selection.enabled());
    assert_eq!(selection.coverage(12.5, 12.5), 0.);
    assert_eq!(selection.coverage(0.5, 0.5), 0.);
}

#[test]
fn layer_alpha_combines_with_existing_selection_in_all_four_modes() {
    let mut doc = Document::new(16, 16).unwrap();
    let id = doc.active_layer();
    doc.layers[0].white = (4, 4);
    let old = Selection::default()
        .apply(
            SelectionShape::geometry(SelectionKind::Rectangle, 2., 0., 4., 4., false),
            SelectionOperation::Replace,
            16,
            16,
        )
        .unwrap();
    for (op, expected) in [
        (SelectionOperation::Replace, [1., 1., 0.]),
        (SelectionOperation::Add, [1., 1., 1.]),
        (SelectionOperation::Subtract, [0., 0., 1.]),
        (SelectionOperation::Intersect, [0., 1., 0.]),
    ] {
        let next = old
            .apply(doc.layer_alpha_shape(id).unwrap(), op, 16, 16)
            .unwrap();
        assert_eq!(
            [
                next.coverage(0.5, 0.5),
                next.coverage(2.5, 0.5),
                next.coverage(4.5, 0.5)
            ],
            expected
        );
    }
}

#[test]
fn layer_alpha_mask_uses_white_coverage_and_group_uses_its_subtree() {
    let mut doc = Document::new(64, 64).unwrap();
    let owner = doc.active_layer();
    doc.layers[0].white = (8, 8);
    let mask = doc.add_mask(owner).unwrap();
    let mut pixels = vec![Pixel::TRANSPARENT; 4096];
    pixels[0] = Pixel::WHITE;
    pixels[1] = Pixel::from_straight([0., 0., 0., 0.25]).unwrap();
    let index = doc.layer_index(mask).unwrap();
    doc.layers[index].tiles.insert(
        TileCoord { x: 0, y: 0 },
        Arc::new(Tile::from_pixels(pixels).unwrap()),
    );
    let raw = selected(&doc, owner);
    assert_eq!(raw.coverage(0.5, 0.5), 1.); // owner's mask is independent
    let white = selected(&doc, mask);
    assert_eq!(white.coverage(0.5, 0.5), 0.);
    assert!((white.coverage(1.5, 0.5) - 191. / 255.).abs() < 1e-6);
    assert_eq!(white.coverage(32.5, 32.5), 1.);
    let group = doc.group_layer(owner, "group").unwrap();
    let shape = selected(&doc, group);
    assert_eq!(shape.coverage(0.5, 0.5), 0.);
    assert!((shape.coverage(1.5, 0.5) - 191. / 255.).abs() < 1e-6);
    assert_eq!(shape.coverage(7.5, 7.5), 1.);
    assert_eq!(shape.coverage(8.5, 7.5), 0.);
}

#[test]
fn layer_alpha_pages_preserve_coverage_and_leave_history_untouched() {
    let mut doc = Document::new(8192, 4096).unwrap();
    let id = doc.active_layer();
    doc.layers[0].white = (8192, 4096);
    let mut pixels = vec![Pixel::WHITE; 4096];
    pixels[0] = Pixel::TRANSPARENT;
    doc.layers[0].tiles.insert(
        TileCoord { x: 0, y: 0 },
        Arc::new(Tile::from_pixels(pixels).unwrap()),
    );
    let revision = doc.revision();
    let history = doc.history_depth();
    let paged=doc.selection_from_layer_alpha(id,crate::SelectionOperation::Replace).unwrap();
    assert_eq!(paged.coverage(0.5,0.5),0.);
    assert_eq!(paged.coverage(0.5,2047.5),1.);
    assert_eq!(paged.coverage(0.5,2048.5),1.);
    assert!(matches!(
        doc.layer_alpha_shape(id),
        Err(Error::ResourceLimit(_))
    ));
    assert_eq!(doc.revision(), revision);
    assert_eq!(doc.history_depth(), history);
    assert!(!doc.selection().enabled());
}
