use super::*;
use std::{thread, time::Instant};
#[test]
fn move_begin_publications_keep_rejections_and_final_history_authoritative() {
    let session = Session::new(64, 64).unwrap();
    let run = |operation| {
        let sequence = session.submit(operation).unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            let info = session.info();
            if info.completed_sequence >= sequence {
                return info;
            }
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(1));
        }
    };
    // Picking needs visible content; an empty transparent layer has no hit.
    run(Operation::NewWhite(64, 64));
    // An acknowledgement of a rejected target must never look like BEGIN.
    let rejected = run(Operation::LayerMove(PAINT_LAYER_MOVE_BEGIN, 9999, 0, 0));
    assert_ne!(rejected.last_error_status, PAINT_OK);
    assert_eq!(rejected.flags & PAINT_SESSION_LAYER_MOVE, 0);
    assert_eq!(rejected.undo_depth, 0);
    let rejected = run(Operation::LayerMoves(vec![1, 9999], false));
    assert_eq!(rejected.flags & PAINT_SESSION_LAYER_MOVE, 0);
    assert_eq!(rejected.undo_depth, 0);
    for operation in [
        Operation::LayerMove(PAINT_LAYER_MOVE_BEGIN, 1, 0, 0),
        Operation::LayerMove(PAINT_LAYER_MOVE_PICK, 0, 0, 0),
        Operation::LayerMoves(vec![1], false),
    ] {
        let begun = run(operation);
        assert_ne!(begun.flags & PAINT_SESSION_LAYER_MOVE, 0);
        assert_eq!(begun.active_layer_id, 1);
        assert_eq!(begun.undo_depth, 0);
        run(Operation::LayerMove(PAINT_LAYER_MOVE_UPDATE, 0, 7, 3));
        let cancelled = run(Operation::LayerMove(PAINT_LAYER_MOVE_CANCEL, 0, 0, 0));
        assert_eq!(cancelled.flags & PAINT_SESSION_LAYER_MOVE, 0);
        assert_eq!(cancelled.undo_depth, 0);
    }
    run(Operation::LayerMove(PAINT_LAYER_MOVE_BEGIN, 1, 0, 0));
    let committed = run(Operation::LayerMove(PAINT_LAYER_MOVE_COMMIT, 0, 9, 4));
    assert_eq!(committed.flags & PAINT_SESSION_LAYER_MOVE, 0);
    assert_eq!(committed.undo_depth, 1);
    let restored = run(Operation::Undo);
    assert_eq!(restored.undo_depth, 0);
    assert_eq!(restored.redo_depth, 1);
}
#[test]
fn selection_edits_reuse_pixels_but_keep_stamps_and_next_paint_fresh() {
    let session = Session::new(128, 128).unwrap();
    let run = |operation| {
        let sequence = session.submit(operation).unwrap();
        let start = Instant::now();
        loop {
            let info = session.info();
            assert!(start.elapsed() < Duration::from_secs(5));
            if info.completed_sequence >= sequence {
                assert_eq!(info.last_error_status, PAINT_OK);
                if let Ok(frame) = session.frame(0) {
                    if frame.revision == info.revision {
                        break frame;
                    }
                }
            }
            thread::sleep(Duration::from_millis(1));
        }
    };
    let base = run(Operation::Selection(crate::selection_api::Edit::Clear));
    let floor = session.shared.floor.load(Ordering::Acquire);
    let shape =
        paint_core::SelectionShape::polygon(vec![[0., 0.], [128., 0.], [128., 128.]], true, 0.)
            .unwrap();
    for operation in [
        Operation::Selection(crate::selection_api::Edit::Styled(
            shape,
            paint_core::SelectionOperation::Replace,
            paint_core::HistoryAction::LassoSelection,
        )),
        Operation::Selection(crate::selection_api::Edit::Invert),
        Operation::Undo,
        Operation::Redo,
        Operation::Wand(paint_core::WandSelection {
            x: 0,
            y: 0,
            sample_size: 1,
            tolerance: 10,
            antialias: true,
            contiguous: true,
            all_layers: false,
            operation: paint_core::SelectionOperation::Replace,
        }),
        Operation::Selection(crate::selection_api::Edit::Clear),
    ] {
        let frame = run(operation);
        assert!(Arc::ptr_eq(&base.frame, &frame.frame));
        assert_eq!(frame.info().revision, session.info().revision);
        assert_eq!(session.shared.floor.load(Ordering::Acquire), floor);
    }
    run(Operation::Begin(
        Box::new(paint_core::Brush::default().into()),
        InputPoint::new(40., 40., 1.),
        0,
    ));
    let painted = run(Operation::End);
    assert!(!Arc::ptr_eq(&base.frame, &painted.frame));
    assert_ne!(base.bytes(), painted.bytes());
    let undo = run(Operation::Undo);
    assert!(!Arc::ptr_eq(&painted.frame, &undo.frame));
    assert_eq!(base.bytes(), undo.bytes());
    let recreated = run(Operation::New(64, 64));
    assert_eq!(recreated.frame.width, 64);
    assert!(!Arc::ptr_eq(&base.frame, &recreated.frame));
}
#[test]
fn transform_begin_defers_pixels_and_keeps_selection_pair_across_geometry_updates() {
    let session = Session::new(128, 128).unwrap();
    let run = |operation| {
        let seq = session.submit(operation).unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        while session.info().completed_sequence < seq {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(session.info().last_error_status, PAINT_OK);
        session.publication()
    };
    run(Operation::Begin(
        Box::new(paint_core::Brush::default().into()),
        InputPoint::new(40., 40., 1.),
        0,
    ));
    run(Operation::End);
    let unselected = run(Operation::TransformLayers(
        vec![session.info().active_layer_id],
        true,
    ));
    let preview = unselected.resident_preview.as_ref().unwrap();
    assert!(
        session.shared.preview_assets.lock().unwrap().is_empty(),
        "unselected BEGIN must publish geometry without encoding legacy pixels"
    );
    let bytes = session
        .transform_resident_assets(preview, 16384, 128 * 1024 * 1024)
        .unwrap();
    assert!(Arc::ptr_eq(
        &bytes,
        &session
            .transform_resident_assets(preview, 16384, 128 * 1024 * 1024)
            .unwrap()
    ));
    run(Operation::Transform(PAINT_TRANSFORM_CANCEL, None));
    assert!(session
        .shared
        .transform_preview_assets
        .lock()
        .unwrap()
        .is_empty());
    let shape =
        paint_core::SelectionShape::polygon(vec![[10., 10.], [90., 10.], [90., 90.]], true, 2.)
            .unwrap();
    run(Operation::Selection(crate::selection_api::Edit::Styled(
        shape,
        paint_core::SelectionOperation::Replace,
        paint_core::HistoryAction::LassoSelection,
    )));
    let publication = run(Operation::TransformLayers(
        vec![session.info().active_layer_id],
        true,
    ));
    let identity = publication.resident_preview.as_ref().unwrap();
    assert!(
        session.shared.preview_assets.lock().unwrap().is_empty(),
        "selected BEGIN must not encode images on the actor"
    );
    let sources = publication.transform_sources.as_ref().unwrap();
    let prepared_id = sources[0].id;
    assert_eq!(sources[1].id, identity.source.id);
    let alternate = session
        .resident_alternate_assets(identity.source.id)
        .unwrap();
    assert_eq!(alternate.0, prepared_id);
    let prepared = alternate.1;
    let full_identity = session
        .transform_source_assets(&sources[1], 16384, 64 * 1024 * 1024)
        .unwrap();
    let full_moving = session
        .transform_source_assets(&sources[0], 16384, 64 * 1024 * 1024)
        .unwrap();
    let identity_bytes = session.resident_assets(identity).unwrap();
    let mut geometry = publication.transform.clone().unwrap();
    for point in &mut geometry.points {
        point[0] += 4.;
    }
    for _ in 0..3 {
        let moved = run(Operation::Transform(
            PAINT_TRANSFORM_UPDATE,
            Some(geometry.clone()),
        ));
        let preview = moved.resident_preview.as_ref().unwrap();
        assert_eq!(preview.source.id, prepared_id);
        assert!(Arc::ptr_eq(
            &full_identity,
            &session
                .transform_source_assets(&sources[1], 16384, 64 * 1024 * 1024)
                .unwrap()
        ));
        assert!(Arc::ptr_eq(
            &full_moving,
            &session
                .transform_source_assets(&sources[0], 16384, 64 * 1024 * 1024)
                .unwrap()
        ));
        assert!(Arc::ptr_eq(
            &prepared,
            &session.resident_assets(preview).unwrap()
        ));
        let initial = run(Operation::Transform(
            PAINT_TRANSFORM_UPDATE,
            publication.transform.clone(),
        ));
        assert!(Arc::ptr_eq(
            &identity_bytes,
            &session
                .resident_assets(initial.resident_preview.as_ref().unwrap())
                .unwrap()
        ));
        assert_eq!(session.shared.preview_assets.lock().unwrap().len(), 2);
    }
    run(Operation::Transform(PAINT_TRANSFORM_CANCEL, None));
    assert!(session.shared.preview_assets.lock().unwrap().is_empty());
}
#[test]
fn resident_preview_keeps_render_floor_but_controls_advance_it() {
    let session = Session::new(128, 128).unwrap();
    let run = |operation| {
        let seq = session.submit(operation).unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        while session.info().completed_sequence < seq {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(session.info().last_error_status, PAINT_OK);
        session.info()
    };
    run(Operation::Begin(
        Box::new(paint_core::Brush::default().into()),
        paint_core::InputPoint::new(40., 40., 1.),
        0,
    ));
    run(Operation::End);
    run(Operation::Liquify(PAINT_LIQUIFY_BEGIN, None));
    let floor = session.shared.floor.load(Ordering::Acquire);
    let dab = paint_core::LiquifyDab {
        tool: 0,
        radius: 24.,
        strength: 0.5,
        density: 1.,
        speed: 1.,
        pressure_enabled: false,
        from: paint_core::InputPoint::new(40., 40., 1.),
        to: paint_core::InputPoint::new(48., 44., 1.),
        elapsed_ms: 16.,
    };
    let preview = run(Operation::Liquify(PAINT_LIQUIFY_DAB, Some(dab)));
    assert!(preview.revision > floor);
    assert_eq!(session.shared.floor.load(Ordering::Acquire), floor);
    let committed = run(Operation::Liquify(PAINT_LIQUIFY_COMMIT, None));
    assert_eq!(
        session.shared.floor.load(Ordering::Acquire),
        committed.revision
    );
    run(Operation::Liquify(PAINT_LIQUIFY_BEGIN, None));
    run(Operation::Liquify(PAINT_LIQUIFY_DAB, Some(dab)));
    let reset = run(Operation::Liquify(PAINT_LIQUIFY_RESET, None));
    assert_eq!(session.shared.floor.load(Ordering::Acquire), reset.revision);
    run(Operation::Liquify(PAINT_LIQUIFY_DAB, Some(dab)));
    let cancelled = run(Operation::Liquify(PAINT_LIQUIFY_CANCEL, None));
    assert_eq!(
        session.shared.floor.load(Ordering::Acquire),
        cancelled.revision
    );
    run(Operation::LayerMove(PAINT_LAYER_MOVE_BEGIN, 1, 0, 0));
    let floor = session.shared.floor.load(Ordering::Acquire);
    let preview = run(Operation::LayerMove(PAINT_LAYER_MOVE_UPDATE, 0, 10, 2));
    assert!(preview.revision > floor);
    assert_eq!(session.shared.floor.load(Ordering::Acquire), floor);
    let committed = run(Operation::LayerMove(PAINT_LAYER_MOVE_COMMIT, 0, 11, 3));
    assert_eq!(
        session.shared.floor.load(Ordering::Acquire),
        committed.revision
    );
}
#[test]
fn eyedropper_maps_document_pixels_to_scaled_fractional_viewports() {
    let mut frame = StampedFrame {
        id: 1,
        request_id: 1,
        generation: 1,
        revision: 1,
        frame: Arc::new(RenderFrame {
            region: Region {
                x: 10.25,
                y: 20.25,
                width: 2.,
                height: 2.,
            },
            width: 2,
            height: 2,
            revision: 1,
            lod: 1,
            pixels: FramePixels::Srgb(vec![
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 64, 32, 0, 128,
            ]),
        }),
    };
    assert_eq!(frame.sample(10, 20).unwrap(), [1., 0., 0., 1.]);
    assert_eq!(frame.sample(11, 20).unwrap(), [0., 1., 0., 1.]);
    // Downscaled output: each output pixel represents two document pixels per axis.
    Arc::get_mut(&mut frame.frame).unwrap().region.width = 4.;
    Arc::get_mut(&mut frame.frame).unwrap().region.height = 4.;
    assert_eq!(frame.sample(12, 20).unwrap(), [0., 1., 0., 1.]);
    assert_eq!(frame.sample(10, 22).unwrap(), [0., 0., 1., 1.]);
    // Enlarged/DPI output: two output pixels per document pixel, with a fractional origin.
    Arc::get_mut(&mut frame.frame).unwrap().region.width = 1.;
    Arc::get_mut(&mut frame.frame).unwrap().region.height = 1.;
    assert_eq!(frame.sample(10, 20).unwrap(), [1., 0., 0., 1.]);
    assert_eq!(frame.sample(i64::MIN, i64::MIN).unwrap(), [1., 0., 0., 1.]);
    let edge = frame.sample(i64::MAX, i64::MAX).unwrap();
    assert_eq!(edge, [0.5, 0.25, 0., 128. / 255.]);
}
#[test]
fn panicked_session_reports_failure_and_remains_releasable() {
    let session = Session::new(64, 64).unwrap();
    session.submit(Operation::PanicForTest).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while session.sender.state() != WorkerState::Panicked {
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(1));
    }
    let info = session.info();
    assert_ne!(info.flags & PAINT_SESSION_FAILED, 0);
    assert_eq!(info.flags & PAINT_SESSION_RUNNING, 0);
    assert_eq!(info.last_error_status, PAINT_INTERNAL_ERROR);
    assert!(session
        .execution_error(info.last_error_sequence)
        .unwrap()
        .contains("quarantined"));
    assert_eq!(
        session.submit(Operation::New(32, 32)).unwrap_err().status,
        PAINT_INTERNAL_ERROR
    );
    assert_eq!(session.frame(0).unwrap_err().status, PAINT_INTERNAL_ERROR);
    assert_eq!(
        session
            .viewport(PaintViewport::default())
            .unwrap_err()
            .status,
        PAINT_INTERNAL_ERROR
    );
    session.stop();
}
