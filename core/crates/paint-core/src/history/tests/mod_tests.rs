use super::*;
#[test]
fn history_verifies_shared_cold_pages_once_without_loading_or_evicting_pixels() {
    let pool = crate::page_pool::PagePool::new(1, 1 << 20);
    let cold = Arc::new(Tile::default());
    pool.attach(&cold).unwrap();
    let hot = Arc::new(Tile::from_pixels(vec![crate::Pixel::WHITE; 4096]).unwrap());
    pool.attach(&hot).unwrap();
    let mut layer = Layer::new(1, "shared".into());
    layer.tiles.insert(TileCoord { x: 0, y: 0 }, cold.clone());
    layer.tiles.insert(TileCoord { x: 1, y: 0 }, hot.clone());
    let command = Command::LayerEdit {
        before: vec![layer.clone()],
        after: vec![layer],
        selection: None,
    };
    let stored = StoredCommand::prepare_result_in(&command, 8192, &pool).unwrap();
    let before = pool.stats();
    stored.materialize_in(Some(&pool)).unwrap();
    let after = pool.stats();
    assert_eq!(after.resident_tiles, before.resident_tiles);
    assert_eq!(
        after.page_reads,
        before.page_reads + 1,
        "shared before/after page verified only once"
    );
    assert_eq!(after.page_writes, before.page_writes);
    // If verification had loaded the cold page, accessing it now would not
    // require another read, and the original hot tile would be evicted.
    cold.try_pixels().unwrap();
    assert_eq!(pool.stats().page_reads, after.page_reads + 1);
    drop(hot.try_pixels().unwrap());
    pool.trim().unwrap();
    pool.corrupt_for_test();
    assert!(stored.materialize_in(Some(&pool)).is_err());
}
#[test]
fn transaction_verification_reuses_cold_pages_but_next_request_rechecks() {
    let pool = crate::page_pool::PagePool::new(1, 1 << 20);
    let cold = Arc::new(Tile::default());
    pool.attach(&cold).unwrap();
    pool.attach(&Arc::new(
        Tile::from_pixels(vec![crate::Pixel::WHITE; 4096]).unwrap(),
    ))
    .unwrap();
    let mut layer = Layer::new(1, "shared transaction".into());
    layer.tiles.insert(TileCoord { x: 0, y: 0 }, cold);
    let command = Command::LayerEdit {
        before: vec![layer.clone()],
        after: vec![layer],
        selection: None,
    };
    let first = StoredCommand::prepare_result_in(&command, 8192, &pool).unwrap();
    let second = StoredCommand::prepare_result_in(&command, 8192, &pool).unwrap();
    let mut verified = HistoryVerification::default();
    let before = pool.stats();
    first
        .materialize_verified_in(Some(&pool), &mut verified)
        .unwrap();
    second
        .materialize_verified_in(Some(&pool), &mut verified)
        .unwrap();
    assert_eq!(pool.stats().page_reads, before.page_reads + 1);
    assert_eq!(pool.stats().resident_tiles, before.resident_tiles);
    assert_eq!(verified.seen.len(), 1);
    second.materialize_in(Some(&pool)).unwrap();
    assert_eq!(pool.stats().page_reads, before.page_reads + 2);
    pool.corrupt_for_test();
    assert!(first.materialize_in(Some(&pool)).is_err());
}
#[test]
fn full_transaction_verification_cache_falls_back_without_skipping_checks() {
    let pool = crate::page_pool::PagePool::new(1, 1 << 20);
    let cold = Arc::new(Tile::default());
    pool.attach(&cold).unwrap();
    pool.attach(&Arc::new(
        Tile::from_pixels(vec![crate::Pixel::WHITE; 4096]).unwrap(),
    ))
    .unwrap();
    let mut verified = HistoryVerification::default();
    verified
        .seen
        .extend((u64::MAX - HistoryVerification::MAX_IDENTITIES as u64)..u64::MAX);
    let before = pool.stats().page_reads;
    verified.verify(&cold).unwrap();
    verified.verify(&cold).unwrap();
    assert_eq!(pool.stats().page_reads, before + 2);
    assert_eq!(verified.seen.len(), HistoryVerification::MAX_IDENTITIES);
    pool.corrupt_for_test();
    assert!(verified.verify(&cold).is_err());
}
#[test]
fn result_references_require_managed_tiles_and_metadata_budget() {
    let pool = crate::page_pool::PagePool::new(4, 1 << 20);
    let tile = Arc::new(Tile::default());
    let command = Command::Stroke {
        layer: 1,
        changes: vec![TileChange {
            coord: TileCoord { x: 0, y: 0 },
            before: None,
            after: Some(tile.clone()),
        }],
    };
    assert!(matches!(
        StoredCommand::prepare_result_in(&command, 1024, &pool).unwrap(),
        StoredCommand::Encoded(..)
    ));
    crate::history_storage::fail_writes_for_test(true);
    let failed = StoredCommand::prepare_result_in(&command, 128, &pool);
    crate::history_storage::fail_writes_for_test(false);
    assert!(failed.is_err());
    pool.attach(&tile).unwrap();
    assert!(matches!(
        StoredCommand::prepare_result_in(&command, 128, &pool).unwrap(),
        StoredCommand::Encoded(..)
    ));
    let result = StoredCommand::prepare_result_in(&command, 1024, &pool)
        .unwrap()
        .with_action(HistoryAction::Liquify);
    assert!(matches!(result, StoredCommand::Paged(..)));
    assert!(result.bytes() <= 1024);
    assert_eq!(result.disk_bytes(), 0);
    assert_eq!(result.action(), HistoryAction::Liquify);
    let foreign = crate::page_pool::PagePool::new(4, 1 << 20);
    assert!(matches!(
        StoredCommand::prepare_result_in(&command, 1024, &foreign).unwrap(),
        StoredCommand::Encoded(..)
    ));
}
#[test]
fn result_metadata_eviction_releases_old_identities() {
    let pool = crate::page_pool::PagePool::new(4, 1 << 20);
    let mut history = History::default();
    let mut first = None;
    for x in 0..2 {
        let tile = Arc::new(Tile::default());
        pool.attach(&tile).unwrap();
        if x == 0 {
            first = Some(Arc::downgrade(&tile));
        }
        let command = Command::Stroke {
            layer: 1,
            changes: vec![TileChange {
                coord: TileCoord { x, y: 0 },
                before: None,
                after: Some(tile),
            }],
        };
        history.commit(
            StoredCommand::prepare_result_in(&command, 1024, &pool).unwrap(),
            1024,
            100,
        );
    }
    assert_eq!(history.undo.len(), 1);
    assert!(history.evicted);
    assert!(history.bytes <= 1024);
    assert!(first.unwrap().upgrade().is_none());
    drop(history);
    assert_eq!(pool.stats().registered_tiles, 0);
}
#[test]
fn layer_result_references_require_owned_pages_and_count_selection_metadata() {
    let pool = crate::page_pool::PagePool::new(4, 1 << 20);
    let tile = Arc::new(Tile::default());
    let mut layer = Layer::new(1, "result".into());
    layer.tiles.insert(TileCoord { x: 0, y: 0 }, tile.clone());
    let mut command = Command::LayerEdit {
        before: vec![layer.clone()],
        after: vec![layer],
        selection: None,
    };
    assert!(matches!(
        StoredCommand::prepare_result_in(&command, 8192, &pool).unwrap(),
        StoredCommand::Encoded(..)
    ));
    pool.attach(&tile).unwrap();
    assert!(matches!(
        StoredCommand::prepare_result_in(&command, 8192, &pool).unwrap(),
        StoredCommand::Paged(..)
    ));
    assert!(matches!(
        StoredCommand::prepare_result_in(&command, 1024, &pool).unwrap(),
        StoredCommand::Encoded(..)
    ));
    let foreign = crate::page_pool::PagePool::new(4, 1 << 20);
    assert!(matches!(
        StoredCommand::prepare_result_in(&command, 8192, &foreign).unwrap(),
        StoredCommand::Encoded(..)
    ));
    let selection = crate::Selection::default();
    let mut shape =
        crate::SelectionShape::geometry(crate::SelectionKind::Mask, 0., 0., 128., 128., false);
    shape.mask =
        Some(crate::SelectionMask::from_alpha(128, 128, vec![128; 128 * 128]).unwrap());
    let selection = selection
        .apply_shape(Some(shape), crate::SelectionOperation::Replace, 128, 128)
        .unwrap();
    if let Command::LayerEdit {
        selection: pair, ..
    } = &mut command
    {
        *pair = Some((selection.clone(), selection));
    }
    assert!(matches!(
        StoredCommand::prepare_result_in(&command, 8192, &pool).unwrap(),
        StoredCommand::Encoded(..)
    ));
}
#[test]
fn disk_quota_evicts_oldest_and_deletes_only_its_backing() {
    let command = Command::Stroke {
        layer: 1,
        changes: vec![TileChange {
            coord: TileCoord { x: 0, y: 0 },
            before: None,
            after: Some(Arc::new(Tile::default())),
        }],
    };
    let first = StoredCommand::prepare(&command, 128).unwrap();
    let second = StoredCommand::prepare(&command, 128)
        .unwrap()
        .with_action(HistoryAction::Eraser);
    let StoredCommand::Encoded(a, _) = &first else {
        unreachable!()
    };
    let StoredCommand::Encoded(b, _) = &second else {
        unreachable!()
    };
    let paths = (a.disk_path_for_test(), b.disk_path_for_test());
    let length = b.disk_bytes();
    let mut history = History::default();
    history.commit(first, 1024, 100);
    history.commit(second, 1024, 100);
    history.trim(1024, 100, length);
    assert_eq!(history.undo.len(), 1);
    assert_eq!(history.undo.back().unwrap().action(), HistoryAction::Eraser);
    assert_eq!(history.disk_bytes, length);
    assert!(!paths.0.exists());
    assert!(paths.1.exists());
    history.undo.back().unwrap().materialize().unwrap();
    drop(history);
    assert!(!paths.1.exists());
}
#[test]
fn lowering_the_command_limit_evicts_oldest_and_drops_redo() {
    let command = Command::Stroke {
        layer: 1,
        changes: vec![TileChange {
            coord: TileCoord { x: 0, y: 0 },
            before: None,
            after: Some(Arc::new(Tile::default())),
        }],
    };
    let mut history = History::default();
    for index in 0..5 {
        let action = if index % 2 == 0 {
            HistoryAction::Brush
        } else {
            HistoryAction::Eraser
        };
        history.commit(
            StoredCommand::prepare(&command, 4096)
                .unwrap()
                .with_action(action),
            1 << 20,
            100,
        );
    }
    assert_eq!(history.undo.len(), 5);
    assert!(!history.evicted);
    // A smaller limit keeps the newest records and marks the boundary unreachable.
    history.apply_command_limit(2);
    assert_eq!(history.undo.len(), 2);
    assert!(history.evicted);
    // Command 5 (index 4) is a brush, so the brush is the newest surviving record.
    assert_eq!(history.undo.back().unwrap().action(), HistoryAction::Brush);
    // Dropping the newest three leaves an eraser at the evicted boundary.
    assert_eq!(history.redo.len(), 0);
    // Undoing twice would present the erased records again; the limit change drops that branch.
    let first = StoredCommand::prepare(&command, 4096)
        .unwrap()
        .with_action(HistoryAction::Brush);
    let mut branched = History::default();
    branched.commit(first, 1 << 20, 100);
    branched.commit(
        StoredCommand::prepare(&command, 4096)
            .unwrap()
            .with_action(HistoryAction::Eraser),
        1 << 20,
        100,
    );
    // Simulate one undo: the newest record moves to the redo branch.
    let moved = branched.undo.pop_back().unwrap();
    branched.bytes -= moved.bytes();
    branched.disk_bytes -= moved.disk_bytes();
    branched.redo.push(moved);
    assert_eq!((branched.undo.len(), branched.redo.len()), (1, 1));
    branched.apply_command_limit(1);
    assert_eq!((branched.undo.len(), branched.redo.len()), (1, 0));
    // A zero limit is rejected by the caller, so it must never silently wipe the history.
    history.apply_command_limit(0);
    assert_eq!(history.undo.len(), 2);
    // Raising the limit only affects future commits.
    let before = history.bytes;
    history.apply_command_limit(64);
    assert_eq!(history.undo.len(), 2);
    assert_eq!(history.bytes, before);
}
