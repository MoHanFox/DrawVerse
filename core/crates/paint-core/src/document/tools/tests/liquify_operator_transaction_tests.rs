use super::*;
fn seed(white: bool) -> Document {
    let mut d = Document::new(600, 600).unwrap();
    let layer = &mut d.layers[0];
    layer.appearance.offset_x = 17;
    layer.appearance.offset_y = -11;
    if white {
        layer.white = (600, 600);
    }
    for ty in 0..10 {
        for tx in 0..10 {
            if (tx + ty) % 5 == 0 {
                continue;
            }
            let pixels = (0..4096)
                .map(|i| {
                    Pixel::from_straight([
                        (i % 61) as f32 / 60.,
                        (i % 67) as f32 / 66.,
                        (tx + ty) as f32 / 18.,
                        (i % 13) as f32 / 12.,
                    ])
                    .unwrap()
                })
                .collect();
            layer.tiles.insert(
                TileCoord::from_signed(tx, ty),
                Arc::new(Tile::from_pixels(pixels).unwrap()),
            );
        }
    }
    d.begin_liquify().unwrap();
    d.begin_liquify_stroke().unwrap();
    d
}
fn dab(tool: u32) -> LiquifyDab {
    LiquifyDab {
        tool,
        radius: 280.,
        strength: 0.6,
        density: 0.7,
        speed: 0.8,
        pressure_enabled: true,
        from: InputPoint::new(280., 290., 0.7),
        to: InputPoint::new(289., 294., 0.8),
        elapsed_ms: 16.,
    }
}
fn pixels(d: &Document) -> Vec<Pixel> {
    (0..600)
        .flat_map(|y| (0..600).map(move |x| d.pixel(x, y)))
        .collect()
}
#[test]
fn four_tools_have_deterministic_fields_pixels_history_offsets_and_implicit_white() {
    for white in [false, true] {
        for tool in 0..4 {
            let mut a = seed(white);
            let mut b = seed(white);
            let original = pixels(&a);
            for tool in [0, tool] {
                assert_eq!(
                    a.liquify_dab(dab(tool)).unwrap(),
                    b.liquify_dab(dab(tool)).unwrap()
                );
                assert_eq!(
                    a.liquify.as_ref().unwrap().field,
                    b.liquify.as_ref().unwrap().field
                );
                assert_eq!(pixels(&a), pixels(&b));
            }
            let preview = pixels(&a);
            assert_ne!(preview, original);
            a.end_liquify_stroke().unwrap();
            b.end_liquify_stroke().unwrap();
            a.undo_liquify().unwrap();
            b.undo_liquify().unwrap();
            assert_eq!(pixels(&a), original);
            assert_eq!(pixels(&b), original);
            a.redo_liquify().unwrap();
            b.redo_liquify().unwrap();
            assert_eq!(pixels(&a), preview);
            assert_eq!(pixels(&b), preview);
            a.cancel_liquify().unwrap();
            b.cancel_liquify().unwrap();
            assert_eq!(pixels(&a), original);
            assert_eq!(pixels(&b), original);
        }
    }
}
#[test]
fn field_budget_failure_keeps_candidate_unpublished() {
    let mut d = seed(false);
    let before = pixels(&d);
    let empty = Arc::new(vec![[0.; 2]; 4096]);
    for x in 0..MAX_FIELD_TILES - 1 {
        d.liquify
            .as_mut()
            .unwrap()
            .field
            .insert(TileCoord::from_signed(1000 + x as i32, 1000), empty.clone());
    }
    let before_field = d.liquify.as_ref().unwrap().field.clone();
    assert!(matches!(
        d.liquify_dab(dab(0)),
        Err(Error::ResourceLimit("liquify displacement memory"))
    ));
    assert_eq!(d.liquify.as_ref().unwrap().field, before_field);
    assert_eq!(pixels(&d), before);
    assert_eq!(d.liquify_history_depth(), Some((0, 0)));
}
