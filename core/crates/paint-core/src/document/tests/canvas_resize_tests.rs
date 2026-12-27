use super::*;
#[test]
fn crop_retains_or_deletes_and_history_restores_dimensions() {
    for delete in [false, true] {
        let mut d = Document::new(130, 80).unwrap();
        d.initialize_white_background().unwrap();
        d.resize_canvas(64, 0, 66, 80, 144, delete, Pixel::WHITE)
            .unwrap();
        assert_eq!(d.dimensions(), (66, 80));
        assert_eq!(d.dpi(), 144);
        d.resize_canvas(-64, 0, 130, 80, 144, false, Pixel::TRANSPARENT)
            .unwrap();
        assert_eq!(
            d.pixel(2, 2),
            if delete {
                Pixel::TRANSPARENT
            } else {
                Pixel::WHITE
            }
        );
        d.undo().unwrap();
        d.undo().unwrap();
        assert_eq!(d.dimensions(), (130, 80));
        assert_eq!(d.dpi(), 72);
        assert_eq!(d.pixel(2, 2), Pixel::WHITE);
        d.redo().unwrap();
        assert_eq!(d.dimensions(), (66, 80));
    }
}
#[test]
fn crop_covers_hidden_locked_groups_masks_and_history_travel() {
    let mut d = Document::new(130, 80).unwrap();
    d.initialize_white_background().unwrap();
    let mask = d.add_mask(1).unwrap();
    d.group_layer(1, "group").unwrap();
    let hidden = d.add_layer("hidden").unwrap();
    let at = d.layer_index(hidden).unwrap();
    d.layers[at].properties.visible = false;
    d.layers[at].appearance.locks = crate::LOCK_ALL;
    let tile = Arc::new(Tile::from_pixels(vec![Pixel::WHITE; 4096]).unwrap());
    d.pool.attach(&tile).unwrap();
    d.layers[at]
        .tiles
        .insert(TileCoord::from_signed(0, 0), tile);
    d.set_selection(crate::Selection::all(130, 80)).unwrap();
    let selection = d.selection.clone();
    let before = d.embedded_layers().unwrap();
    let depth = d.history_depth().0;
    d.resize_canvas(64, 0, 66, 80, 240, true, Pixel::WHITE)
        .unwrap();
    assert_eq!(d.pixel(0, 0), Pixel::WHITE);
    assert!(d.layer(hidden).unwrap().tiles.is_empty());
    assert!(d.layer(mask).unwrap().placed.is_none());
    assert!(!d.selection.enabled());
    d.select_history(depth).unwrap();
    assert_eq!(d.embedded_layers().unwrap(), before);
    assert_eq!(d.selection, selection);
    assert_eq!(d.dimensions(), (130, 80));
    assert_eq!(d.dpi(), 72);
    d.select_history(depth + 1).unwrap();
    assert_eq!(d.dimensions(), (66, 80));
    assert_eq!(d.dpi(), 240);
}
#[test]
fn encoded_history_and_failure_preserve_canvas() {
    let mut d = Document::with_options(
        192,
        128,
        DocumentOptions {
            max_history_bytes: 2 * TILE_BYTES + 256,
            ..Default::default()
        },
    )
    .unwrap();
    d.initialize_white_background().unwrap();
    d.resize_canvas(32, 0, 160, 128, 300, true, Pixel::WHITE)
        .unwrap();
    d.undo().unwrap();
    assert_eq!(d.dimensions(), (192, 128));
    assert_eq!(d.dpi(), 72);
    d.redo().unwrap();
    assert_eq!(d.dimensions(), (160, 128));
    let size = d.dimensions();
    let rev = d.revision();
    d.options.max_history_bytes = 1024; // Force the encoded fallback rather than result references.
    crate::history_storage::fail_writes_for_test(true);
    let result = d.resize_canvas(-32, 0, 192, 128, 144, false, Pixel::WHITE);
    crate::history_storage::fail_writes_for_test(false);
    assert!(result.is_err());
    assert_eq!(d.dimensions(), size);
    assert_eq!(d.revision(), rev);
    assert_eq!(d.dpi(), 300);
}
#[test]
fn canvas_result_history_reuses_warm_and_cold_page_identities() {
    for resident in [1, 16] {
        for delete in [false, true] {
            let mut d = super::super::liquify_result_history_tests::document(resident);
            d.set_selection(crate::Selection::all(128, 128)).unwrap();
            let depth = d.history_depth().0;
            let selection = d.selection.clone();
            let before = d.layers.clone();
            d.resize_canvas(16, 0, 96, 128, 300, delete, Pixel::WHITE)
                .unwrap();
            assert!(matches!(
                d.history.undo.back(),
                Some(StoredCommand::Paged(..))
            ));
            assert_eq!(d.history_disk_bytes(), 0);
            let after = d.layers.clone();
            let stats = d.storage_stats();
            for _ in 0..3 {
                d.select_history(depth).unwrap();
                assert_eq!(d.dimensions(), (128, 128));
                assert_eq!(d.dpi(), 72);
                assert_eq!(d.selection, selection);
                for (a, b) in d.layers.iter().zip(&before) {
                    for (key, tile) in &a.tiles {
                        assert!(Arc::ptr_eq(tile, &b.tiles[key]));
                    }
                }
                d.select_history(depth + 1).unwrap();
                assert_eq!(d.dimensions(), (96, 128));
                assert_eq!(d.dpi(), 300);
                for (a, b) in d.layers.iter().zip(&after) {
                    for (key, tile) in &a.tiles {
                        assert!(Arc::ptr_eq(tile, &b.tiles[key]));
                    }
                }
            }
            assert_eq!(d.storage_stats().registered_tiles, stats.registered_tiles);
            if resident == 16 {
                assert_eq!(d.storage_stats().page_reads, stats.page_reads);
            }
            d.trim_storage().unwrap();
            assert!(d.storage_stats().resident_tiles <= resident);
        }
    }
}
#[test]
fn expansion_fills_only_new_region_and_invalid_is_atomic() {
    let mut d = Document::new(70, 65).unwrap();
    let color = Pixel::from_straight([1., 0., 0., 1.]).unwrap();
    d.resize_canvas(-3, -2, 76, 70, 300, false, color).unwrap();
    assert_eq!(d.pixel(0, 0), color);
    assert_eq!(d.pixel(4, 3), Pixel::TRANSPARENT);
    let rev = d.revision();
    assert!(d.resize_canvas(0, 0, 0, 70, 300, false, color).is_err());
    assert_eq!(d.revision(), rev);
}
