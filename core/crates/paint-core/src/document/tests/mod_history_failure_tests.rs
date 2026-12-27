use super::*;
fn document() -> Document {
    let mut tiles = BTreeMap::new();
    for y in 0..2 {
        for x in 0..3 {
            let pixels = (0..4096)
                .map(|i| Pixel::from_straight([i as f32 / 4096., 0.3, 0.2, 1.]).unwrap())
                .collect();
            tiles.insert(TileCoord { x, y }, Tile::from_pixels(pixels).unwrap());
        }
    }
    Document::from_import(
        192,
        128,
        vec![crate::ImportedLayer {
            name: "noise".into(),
            properties: LayerProperties::default(),
            tiles,
        }],
        0,
        DocumentOptions {
            max_history_bytes: 2 * TILE_BYTES + 256,
            ..Default::default()
        },
    )
    .unwrap()
}
fn pixels(doc: &Document) -> Vec<[u32; 4]> {
    (0..128)
        .flat_map(|y| (0..192).map(move |x| doc.pixel(x, y).components().map(f32::to_bits)))
        .collect()
}
fn paint(doc: &mut Document) {
    doc.begin_stroke(
        Brush {
            radius: 128.,
            ..Default::default()
        },
        InputPoint::new(96., 64., 1.),
    )
    .unwrap();
}
#[test]
fn wet_history_failure_restores_pixels_and_keeps_external_carrier() {
    for colored in [false, true] {
        let mut doc = document();
        doc.set_layer_properties(
            1,
            LayerProperties {
                visible: true,
                opacity: 0.8,
            },
        )
        .unwrap();
        let original = pixels(&doc);
        let depth = doc.history_depth();
        let mut definition = BrushDefinition {
            brush: Brush {
                radius: 128.,
                opacity: 0.4,
                ..Default::default()
            },
            tip: crate::BrushTip {
                pressure_size: false,
                pressure_flow: false,
                ..Default::default()
            },
            ..Default::default()
        };
        let carrier = crate::WetCarrier::new(
            crate::WetMix::new(0., 0., 0., 1., 1., 0.).unwrap(),
            256.,
            definition.brush.color,
        )
        .unwrap();
        if colored {
            definition.dynamics.color =
                crate::ColorDynamics::new(true, 0.4, 0.6, 0.2, 0.2, true, u64::MAX).unwrap();
        }
        doc.begin_wet_brush_stroke(definition, InputPoint::new(96., 64., 1.), &carrier, false)
            .unwrap();
        crate::history_storage::fail_writes_for_test(true);
        crate::history::force_encoded_for_test(true);
        let result = doc.end_wet_brush_stroke();
        crate::history::force_encoded_for_test(false);
        crate::history_storage::fail_writes_for_test(false);
        assert!(matches!(result, Err(Error::HistoryStorage(_))));
        assert_eq!(pixels(&doc), original);
        assert_eq!(doc.history_depth(), depth);
        assert!(!doc.stroke_active());
        assert_eq!(carrier.revision(), 0);
        doc.undo().unwrap();
        assert_eq!(doc.layer(1).unwrap().properties().opacity, 1.);
    }
}
#[test]
fn history_write_failure_rolls_back_stroke_and_preserves_prior_history() {
    let mut doc = document();
    doc.set_layer_properties(
        1,
        LayerProperties {
            visible: true,
            opacity: 0.8,
        },
    )
    .unwrap();
    let original = pixels(&doc);
    let history = doc.history_depth();
    paint(&mut doc);
    crate::history_storage::fail_writes_for_test(true);
    crate::history::force_encoded_for_test(true);
    let result = doc.end_stroke();
    crate::history::force_encoded_for_test(false);
    crate::history_storage::fail_writes_for_test(false);
    assert!(matches!(result, Err(Error::HistoryStorage(_))));
    assert_eq!(pixels(&doc), original);
    assert_eq!(doc.history_depth(), history);
    assert!(!doc.stroke_active());
    doc.undo().unwrap();
    assert_eq!(doc.layer(1).unwrap().properties().opacity, 1.);
}
#[test]
fn liquify_result_commit_avoids_redundant_history_writes_and_undo_is_exact() {
    let mut doc = document();
    let original = pixels(&doc);
    let depth = doc.history_depth();
    let dab = crate::LiquifyDab {
        tool: 0,
        radius: 100.,
        strength: 0.5,
        density: 1.,
        speed: 1.,
        pressure_enabled: false,
        from: InputPoint::new(80., 64., 1.),
        to: InputPoint::new(104., 64., 1.),
        elapsed_ms: 16.,
    };
    doc.begin_liquify().unwrap();
    doc.liquify_dab(dab).unwrap();
    let preview = pixels(&doc);
    assert_ne!(preview, original);
    assert_eq!(doc.history_depth(), depth);
    doc.cancel_liquify().unwrap();
    assert_eq!(pixels(&doc), original);
    doc.begin_liquify().unwrap();
    doc.liquify_dab(dab).unwrap();
    // The immutable results already have bounded document backing. A second
    // encoded history file is unnecessary, even at this low history budget.
    crate::history_storage::fail_writes_for_test(true);
    let result = doc.commit_liquify();
    crate::history_storage::fail_writes_for_test(false);
    assert!(result.unwrap());
    assert!(!doc.liquify_active());
    let final_pixels = pixels(&doc);
    assert_eq!(doc.history_disk_bytes(), 0);
    assert!(matches!(
        doc.history.undo.back(),
        Some(StoredCommand::Paged(..))
    ));
    doc.undo().unwrap();
    assert_eq!(pixels(&doc), original);
    doc.redo().unwrap();
    assert_eq!(pixels(&doc), final_pixels);
}
#[test]
fn damaged_backing_does_not_partially_undo_or_redo() {
    for redo in [false, true] {
        let mut doc = document();
        paint(&mut doc);
        doc.end_stroke().unwrap();
        let stored = doc.history.undo.back().unwrap();
        let command = stored.materialize_in(Some(&doc.pool)).unwrap();
        let action = stored.action();
        let encoded = StoredCommand::prepare_in(
            &command,
            doc.options.max_history_bytes,
            doc.pool.storage(),
        )
        .unwrap()
        .with_action(action);
        *doc.history.undo.back_mut().unwrap() = encoded;
        if redo {
            doc.undo().unwrap();
        }
        let original = pixels(&doc);
        let depth = doc.history_depth();
        let revision = doc.revision();
        let stored = if redo {
            doc.history.redo.last_mut().unwrap()
        } else {
            doc.history.undo.back_mut().unwrap()
        };
        let StoredCommand::Encoded(payload, _) = stored else {
            unreachable!()
        };
        payload.truncate_for_test();
        assert!(if redo { doc.redo() } else { doc.undo() }.is_err());
        assert_eq!(pixels(&doc), original);
        assert_eq!(doc.history_depth(), depth);
        assert_eq!(doc.revision(), revision);
    }
}
#[test]
fn structural_history_write_failure_preserves_group_membership_revision_and_history() {
    let mut doc = Document::with_options(
        64,
        64,
        DocumentOptions {
            max_history_bytes: 2 * TILE_BYTES + 256,
            ..Default::default()
        },
    )
    .unwrap();
    for i in 0..120 {
        doc.add_layer(format!("{i:04}{}", "n".repeat(1000)))
            .unwrap();
    }
    let revision = doc.revision();
    let history = doc.history_depth();
    let active = doc.active_layer();
    crate::history_storage::fail_writes_for_test(true);
    let result = doc.group_layer(active, "failed group");
    crate::history_storage::fail_writes_for_test(false);
    assert!(matches!(result, Err(Error::HistoryStorage(_))));
    assert_eq!(doc.revision(), revision);
    assert_eq!(doc.history_depth(), history);
    assert_eq!(doc.layers().len(), 121);
    assert_eq!(doc.active_layer(), active);
    assert!(doc.layers().iter().all(|l| !l.group && l.parent == 0));
    let group = doc.group_layer(active, "working group").unwrap();
    assert!(doc.history_disk_bytes() > 0);
    doc.undo().unwrap();
    assert!(doc.layer(group).is_none());
    doc.redo().unwrap();
    assert_eq!(doc.layer(active).unwrap().parent, group);
}
