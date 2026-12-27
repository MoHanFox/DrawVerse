use super::*;
#[test]
fn group_history_write_failure_preserves_structure_redo_and_next_id() {
    let imported = (0..512)
        .map(|_| crate::ImportedLayer {
            name: "layer".repeat(200),
            properties: Default::default(),
            tiles: Default::default(),
        })
        .collect();
    let mut doc = Document::from_import(
        64,
        64,
        imported,
        0,
        DocumentOptions {
            max_history_bytes: 2 * TILE_BYTES + 256,
            ..Default::default()
        },
    )
    .unwrap();
    let added = doc.add_layer("redo").unwrap();
    doc.undo().unwrap();
    let before = doc.structure();
    let depth = doc.history_depth();
    let revision = doc.revision();
    let next = doc.next_layer_id;
    let active = doc.active_layer;
    crate::history_storage::fail_writes_for_test(true);
    let result = doc.group_layers(&[1, 512], "group");
    crate::history_storage::fail_writes_for_test(false);
    assert!(matches!(result, Err(Error::HistoryStorage(_))));
    assert_eq!(
        doc.structure()
            .iter()
            .map(|l| (l.id, l.parent))
            .collect::<Vec<_>>(),
        before.iter().map(|l| (l.id, l.parent)).collect::<Vec<_>>()
    );
    assert_eq!(doc.history_depth(), depth);
    assert_eq!(doc.revision(), revision);
    assert_eq!(doc.next_layer_id, next);
    assert_eq!(doc.active_layer, active);
    doc.redo().unwrap();
    assert!(doc.layer(added).is_some());
}
#[test]
fn history_write_failure_leaves_the_entire_batch_and_redo_intact() {
    let mut doc = Document::with_options(
        192,
        64,
        DocumentOptions {
            max_history_bytes: 2 * TILE_BYTES + 256,
            ..Default::default()
        },
    )
    .unwrap();
    let a = doc.add_layer("a").unwrap();
    for x in [16., 80., 144.] {
        doc.begin_stroke(Brush::default(), InputPoint::new(x, 16., 1.))
            .unwrap();
        doc.end_stroke().unwrap();
    }
    let b = doc.add_layer("b").unwrap();
    doc.undo().unwrap();
    let ids = doc.layers.iter().map(|l| l.id).collect::<Vec<_>>();
    let depth = doc.history_depth();
    let revision = doc.revision();
    let pixels = doc.pixel(80, 16);
    crate::history_storage::fail_writes_for_test(true);
    let result = doc.remove_layers(&[a], false);
    crate::history_storage::fail_writes_for_test(false);
    assert!(matches!(result, Err(Error::HistoryStorage(_))));
    assert_eq!(doc.layers.iter().map(|l| l.id).collect::<Vec<_>>(), ids);
    assert_eq!(doc.revision(), revision);
    assert_eq!(doc.history_depth(), depth);
    assert_eq!(doc.pixel(80, 16), pixels);
    doc.redo().unwrap();
    assert!(doc.layer(b).is_some());
}
