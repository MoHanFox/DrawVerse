use super::*;
#[test]
fn quarter_turn_mask_selection_and_atomic_limit() {
    let mut d = Document::new(131, 79).unwrap();
    let mut shape =
        crate::SelectionShape::geometry(crate::SelectionKind::Mask, 2., 3., 3., 2., false);
    shape.mask =
        Some(crate::SelectionMask::from_alpha(3, 2, vec![0, 10, 255, 90, 130, 200]).unwrap());
    d.set_selection(
        crate::Selection::from_steps(
            true,
            vec![crate::SelectionStep {
                operation: crate::SelectionOperation::Replace,
                shape: Some(shape),
            }],
        )
        .unwrap(),
    )
    .unwrap();
    let selection = d.selection.clone();
    d.rotate_image(true).unwrap();
    for y in 0..79 {
        for x in 0..131 {
            assert_eq!(
                selection.coverage(x as f64 + 0.5, y as f64 + 0.5),
                d.selection.coverage((78 - y) as f64 + 0.5, x as f64 + 0.5)
            );
        }
    }
    d.undo().unwrap();
    assert_eq!(d.selection, selection);
    let tile = Arc::new(Tile::from_pixels(vec![Pixel::WHITE; 4096]).unwrap());
    d.layers[0]
        .tiles
        .insert(TileCoord::from_signed(-1, 0), tile);
    d.options.max_document_tiles = 0;
    let depth = d.history_depth();
    let revision = d.revision;
    assert!(d.rotate_image(true).is_err());
    assert_eq!(d.dimensions(), (131, 79));
    assert_eq!(d.history_depth(), depth);
    assert_eq!(d.revision, revision);
    assert_eq!(d.selection, selection);
}
#[test]
fn quarter_turn_cold_history_pixels_selection_and_four_turns() {
    for clockwise in [true, false] {
        let mut d = Document::with_options(
            129,
            77,
            DocumentOptions {
                max_history_bytes: 2 * TILE_BYTES + 256,
                max_resident_tiles: 1,
                ..Default::default()
            },
        )
        .unwrap();
        d.initialize_white_background().unwrap();
        let mut pixels = vec![Pixel::WHITE; 4096];
        pixels[65] = Pixel::TRANSPARENT;
        pixels[100] = Pixel::from_straight([0.2, 0.4, 0.8, 0.7]).unwrap();
        let tile = Arc::new(Tile::from_pixels(pixels).unwrap());
        d.pool.attach(&tile).unwrap();
        d.layers[0].tiles.insert(TileCoord::from_signed(0, 0), tile);
        d.set_selection(crate::Selection::all(129, 77)).unwrap();
        let original = d.layers.clone();
        let selection = d.selection.clone();
        let depth = d.history_depth().0;
        d.rotate_image(clockwise).unwrap();
        assert_eq!(d.dimensions(), (77, 129));
        assert!(matches!(
            d.history.undo.back(),
            Some(StoredCommand::Paged(..))
        ));
        for y in 0..77 {
            for x in 0..129 {
                let (nx, ny) = if clockwise { (76 - y, x) } else { (y, 128 - x) };
                assert_eq!(
                    d.pixel(nx, ny),
                    SourceSampler::new(&original[0])
                        .pixel(x as i64, y as i64)
                        .unwrap()
                );
            }
        }
        d.select_history(depth).unwrap();
        assert_eq!(d.dimensions(), (129, 77));
        assert_eq!(d.selection, selection);
        d.redo().unwrap();
        assert_eq!(d.dimensions(), (77, 129));
        for _ in 0..3 {
            d.rotate_image(clockwise).unwrap();
        }
        assert_eq!(d.dimensions(), (129, 77));
        assert_eq!(d.selection, selection);
        for y in 0..77 {
            for x in 0..129 {
                assert_eq!(
                    d.pixel(x, y),
                    SourceSampler::new(&original[0])
                        .pixel(x as i64, y as i64)
                        .unwrap()
                );
            }
        }
    }
}
