use super::*;
#[test]
fn spilled_history_failure_preserves_pending_preview_and_can_retry() {
    let mut d = Document::with_options(
        96,
        96,
        DocumentOptions {
            max_history_bytes: 2 * TILE_BYTES + 256,
            ..Default::default()
        },
    )
    .unwrap();
    d.begin_stroke(
        Brush {
            radius: 9.,
            ..Default::default()
        },
        InputPoint::new(40., 40., 1.),
    )
    .unwrap();
    d.end_stroke().unwrap();
    let image = |d: &Document| {
        (0..96)
            .flat_map(|y| (0..96).map(move |x| d.pixel(x, y)))
            .collect::<Vec<_>>()
    };
    let original = image(&d);
    let formal = d.history_depth();
    d.begin_liquify().unwrap();
    d.begin_liquify_stroke().unwrap();
    d.liquify_dab(LiquifyDab {
        tool: 0,
        radius: 24.,
        strength: 0.5,
        density: 1.,
        speed: 1.,
        pressure_enabled: false,
        from: InputPoint::new(40., 40., 1.),
        to: InputPoint::new(48., 44., 1.),
        elapsed_ms: 100.,
    })
    .unwrap();
    let preview = image(&d);
    crate::history_storage::fail_writes_for_test(true);
    let result = d.end_liquify_stroke();
    crate::history_storage::fail_writes_for_test(false);
    assert!(matches!(result, Err(Error::HistoryStorage(_))));
    assert_eq!(image(&d), preview);
    assert_eq!(d.liquify_history_depth(), Some((0, 0)));
    assert!(d.end_liquify_stroke().unwrap());
    assert!(
        d.liquify.as_ref().unwrap().history.undo[0]
            .fields
            .disk_bytes()
            > 0
    );
    d.undo_liquify().unwrap();
    assert_eq!(image(&d), original);
    d.redo_liquify().unwrap();
    assert_eq!(image(&d), preview);
    d.cancel_liquify().unwrap();
    assert_eq!(d.history_depth(), formal);
    assert_eq!(image(&d), original);
}
