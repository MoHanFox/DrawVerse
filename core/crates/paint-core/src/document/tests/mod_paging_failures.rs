use super::*;
#[test]
fn corrupt_shared_history_page_does_not_change_pixels_revision_or_stack() {
    let tiles = (0..2)
        .map(|x| {
            let pixels = (0..4096)
                .map(|i| Pixel::from_straight([i as f32 / 4096., 0.3, 0.4, 1.]).unwrap())
                .collect();
            (TileCoord { x, y: 0 }, Tile::from_pixels(pixels).unwrap())
        })
        .collect();
    let mut doc = Document::from_import(
        128,
        64,
        vec![crate::ImportedLayer {
            name: "noise".into(),
            properties: LayerProperties::default(),
            tiles,
        }],
        0,
        DocumentOptions {
            max_resident_tiles: 1,
            ..Default::default()
        },
    )
    .unwrap();
    doc.begin_stroke(Brush::default(), InputPoint::new(16., 16., 1.))
        .unwrap();
    doc.end_stroke().unwrap();
    assert!(matches!(
        doc.history.undo.back(),
        Some(StoredCommand::Paged(..))
    ));
    let pixel = doc.try_pixel(16, 16).unwrap();
    let revision = doc.revision();
    let depth = doc.history_depth();
    doc.pool.corrupt_for_test();
    assert!(matches!(doc.undo(), Err(Error::Storage(_))));
    assert_eq!(doc.try_pixel(16, 16).unwrap(), pixel);
    assert_eq!(doc.revision(), revision);
    assert_eq!(doc.history_depth(), depth);
}
#[test]
fn scratch_write_failure_restores_whole_stroke_and_prior_history() {
    let mut doc = Document::with_options(
        256,
        256,
        DocumentOptions {
            max_resident_tiles: 1,
            ..Default::default()
        },
    )
    .unwrap();
    doc.set_layer_properties(
        1,
        LayerProperties {
            opacity: 0.8,
            visible: true,
        },
    )
    .unwrap();
    let history = doc.history_depth();
    crate::page_pool::fail_writes_for_test(true);
    let result = doc.begin_stroke(
        Brush {
            radius: 128.,
            ..Default::default()
        },
        InputPoint::new(128., 128., 1.),
    );
    crate::page_pool::fail_writes_for_test(false);
    assert!(matches!(result, Err(Error::Storage(_))));
    assert_eq!(doc.tile_count(), 0);
    assert_eq!(doc.history_depth(), history);
    assert!(!doc.stroke_active());
    assert_eq!(doc.storage_stats().resident_tiles, 0);
    doc.begin_stroke(Brush::default(), InputPoint::new(20., 20., 1.))
        .unwrap();
    doc.end_stroke().unwrap();
    assert_eq!(doc.history_depth().0, history.0 + 1);
}
