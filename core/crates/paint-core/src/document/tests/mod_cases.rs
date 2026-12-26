#[test]
fn blend_preview_snapshot_shares_tiles_without_mutating_document() {
    let mut doc = Document::new(32, 32).unwrap();
    doc.begin_stroke(Brush::default(), InputPoint::new(16., 16., 1.))
        .unwrap();
    doc.end_stroke().unwrap();
    let top = doc.add_layer("red").unwrap();
    doc.begin_stroke(
        Brush {
            color: Pixel::from_straight([1., 0., 0., 1.]).unwrap(),
            ..Brush::default()
        },
        InputPoint::new(16., 16., 1.),
    )
    .unwrap();
    doc.end_stroke().unwrap();
    let snapshot = doc.snapshot();
    let revision = doc.revision();
    let history = doc.history_depth();
    let preview = snapshot
        .clone()
        .with_layer_blend(top, crate::BlendMode::Multiply)
        .unwrap();
    assert_eq!(preview.pixel(16, 16).components(), [0., 0., 0., 1.]);
    assert_eq!(snapshot.pixel(16, 16).components(), [1., 0., 0., 1.]);
    assert_eq!(doc.snapshot().pixel(16, 16), snapshot.pixel(16, 16));
    assert_eq!(doc.revision(), revision);
    assert_eq!(doc.history_depth(), history);
    assert!(Arc::ptr_eq(
        snapshot.layers[1].tiles.values().next().unwrap(),
        preview.layers[1].tiles.values().next().unwrap()
    ));
    assert!(snapshot
        .with_layer_blend(9999, crate::BlendMode::Multiply)
        .is_err());
}

#[test]
fn history_actions_survive_encoded_eviction_undo_redo_and_branching() {
    crate::history::force_encoded_for_test(true);
    use crate::HistoryAction::*;
    let mut doc = Document::with_options(
        128,
        32,
        DocumentOptions {
            max_history_bytes: 2 * TILE_BYTES + 256,
            max_history_commands: 3,
            ..Default::default()
        },
    )
    .unwrap();
    let point = InputPoint::new(16., 16., 1.);
    for i in 0..150 {
        doc.begin_stroke(
            crate::Brush {
                radius: 1.,
                color: if i % 2 == 0 {
                    Pixel::WHITE
                } else {
                    Pixel::from_straight([0., 0., 0., 1.]).unwrap()
                },
                ..Default::default()
            },
            point,
        )
        .unwrap();
        doc.stroke_to(InputPoint::new(80., 16., 1.)).unwrap();
        assert!(doc.end_stroke().unwrap());
    }
    assert_eq!(doc.history_depth(), (3, 0));
    assert_eq!(doc.history_actions(), vec![Truncated, Brush, Brush, Brush]);
    assert!(matches!(
        doc.history.undo.back(),
        Some(StoredCommand::Encoded(..))
    ));
    doc.begin_stroke(
        crate::Brush {
            radius: 1.,
            mode: BrushMode::Erase,
            ..Default::default()
        },
        point,
    )
    .unwrap();
    doc.stroke_to(InputPoint::new(80., 16., 1.)).unwrap();
    doc.end_stroke().unwrap();
    let actions = doc.history_actions();
    assert_eq!(actions.last(), Some(&Eraser));
    doc.undo().unwrap();
    assert_eq!(doc.history_actions(), actions);
    doc.redo().unwrap();
    assert_eq!(doc.history_actions(), actions);
    doc.undo().unwrap();
    doc.set_selection_with_action(crate::Selection::all(128, 32), SelectAll)
        .unwrap();
    assert_eq!(doc.history_depth(), (3, 0));
    assert_eq!(doc.history_actions().last(), Some(&SelectAll));
    assert!(!doc.history_actions().contains(&Eraser));
    crate::history::force_encoded_for_test(false);
}

#[test]
fn large_round_smudge_matches_scalar() {
    let mut fast = Document::new(600, 520).unwrap();
    let mut slow = Document::new(600, 520).unwrap();
    slow.reference_round_path = true;
    for doc in [&mut fast, &mut slow] {
        doc.begin_stroke(
            Brush {
                radius: 172.,
                color: Pixel::WHITE,
                ..Default::default()
            },
            InputPoint::new(170., 240., 1.),
        )
        .unwrap();
        assert!(doc.end_stroke().unwrap());
        doc.begin_stroke(
            Brush {
                radius: 256.,
                opacity: 0.5,
                spacing: 0.125,
                mode: BrushMode::Smudge {
                    all_layers: false,
                    finger_painting: false,
                    pressure_strength: false,
                },
                ..Default::default()
            },
            InputPoint::new(232., 240., 1.),
        )
        .unwrap();
        doc.stroke_to(InputPoint::new(360., 240., 1.)).unwrap();
        doc.stroke_to(InputPoint::new(302.25, 309.5, 1.)).unwrap();
        assert!(doc.end_stroke().unwrap());
    }
    for step in 0..3 {
        for doc in [&mut fast, &mut slow] {
            if step == 1 {
                assert!(doc.undo().unwrap());
            }
            if step == 2 {
                assert!(doc.redo().unwrap());
            }
        }
        for (key, t) in &fast.layers[0].tiles {
            assert!(
                t.try_pixels().unwrap() == slow.layers[0].tiles[key].try_pixels().unwrap(),
                "{step} {key:?}"
            );
        }
        assert_eq!(fast.layers[0].tiles.len(), slow.layers[0].tiles.len());
    }
}
