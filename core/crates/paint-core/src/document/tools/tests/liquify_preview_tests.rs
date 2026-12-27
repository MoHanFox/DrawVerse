use super::*;
use paint_ops::{Cpu, Executor, Operator};
use std::sync::atomic::AtomicUsize;
#[derive(Debug, Default)]
struct Count {
    remaps: AtomicUsize,
}
impl Executor for Count {
    fn name(&self) -> String {
        "count".into()
    }
    fn execute(&self, op: &Operator) -> std::result::Result<Vec<[f32; 4]>, String> {
        if !matches!(op, Operator::Elastic(_)) {
            self.remaps.fetch_add(1, Ordering::Relaxed);
        }
        Cpu.execute(op)
    }
}
fn seed() -> Document {
    let mut d = Document::new(128, 96).unwrap();
    d.layers[0].appearance.offset_x = 7;
    d.layers[0].appearance.offset_y = -3;
    for (tx, ty) in [(-1, 0), (0, 0), (1, 0), (0, 1)] {
        let pixels = (0..4096)
            .map(|i| {
                Pixel::from_straight([(i % 64) as f32 / 63., (i / 64) as f32 / 63., 0.2, 0.7])
                    .unwrap()
            })
            .collect();
        d.layers[0].tiles.insert(
            TileCoord::from_signed(tx, ty),
            Arc::new(Tile::from_pixels(pixels).unwrap()),
        );
    }
    d
}

fn subtree_seed() -> (Document, LayerId) {
    let mut d = seed();
    let bottom = d.active_layer();
    let group = d.group_layer(bottom, "below").unwrap();
    let at = d.layer_index(bottom).unwrap();
    d.layers[at].appearance.blend = crate::BlendMode::Multiply;
    d.add_mask(group).unwrap();
    let moving = d.add_layer("moving").unwrap();
    d.reparent_layer(moving, 0).unwrap();
    let above = d.add_layer("above").unwrap();
    for (id, color) in [(moving, [1., 0.1, 0.2, 0.7]), (above, [0.1, 1., 0.3, 0.4])] {
        let at = d.layer_index(id).unwrap();
        d.layers[at].tiles.insert(
            TileCoord::from_signed(0, 0),
            Arc::new(
                Tile::from_pixels(vec![Pixel::from_straight(color).unwrap(); 4096]).unwrap(),
            ),
        );
        d.layers[at].properties.opacity = 0.65;
    }
    let group = d.group_layer(above, "above").unwrap();
    let outer = d.group_layer(group, "nested above").unwrap();
    for id in [above, group, outer] {
        let mask = d.add_mask(id).unwrap();
        let at = d.layer_index(mask).unwrap();
        d.layers[at].tiles.insert(
            TileCoord::from_signed(0, 0),
            Arc::new(Tile::from_pixels(vec![Pixel::WHITE.scaled(0.25); 4096]).unwrap()),
        );
        let at = d.layer_index(id).unwrap();
        d.layers[at].properties.opacity = 0.55;
    }
    d.set_active_layer(moving).unwrap();
    (d, moving)
}

#[test]
fn unrelated_masked_subtrees_split_without_changing_compositing() {
    let (d, moving) = subtree_seed();
    let source = d.resident_source(moving).unwrap();
    assert!(source.below.layers.iter().any(|l| l.group));
    assert!(source.above.layers.iter().any(|l| l.mask));
    for y in (0..96).step_by(3) {
        for x in (0..128).step_by(3) {
            let image = source.image.pixel(
                (x as i32 - source.bounds[0]) as u32,
                (y as i32 - source.bounds[1]) as u32,
            );
            let split = source
                .above
                .pixel(x, y)
                .over(image.over(source.below.pixel(x, y)));
            for (a, b) in split
                .components()
                .into_iter()
                .zip(d.pixel(x, y).components())
            {
                assert!((a - b).abs() < 1e-6, "split mismatch at {x},{y}: {a} / {b}");
            }
        }
    }
    let (mut d, moving) = subtree_seed();
    let above = d
        .layers
        .iter()
        .position(|l| l.name == "above" && !l.group)
        .unwrap();
    d.layers[above].appearance.blend = crate::BlendMode::Multiply;
    assert!(
        d.resident_source(moving).is_none(),
        "backdrop-dependent foreground"
    );
    d.layers[above].appearance.blend = crate::BlendMode::Normal;
    // An owner mask still needs its own presentation path, not an unrelated mask split.
    let mask = d.add_mask(moving).unwrap();
    let at = d.layer_index(mask).unwrap();
    d.layers[at].tiles.insert(
        TileCoord::from_signed(0, 0),
        Arc::new(
            Tile::from_pixels(vec![Pixel::from_straight([0., 0., 0., 1.]).unwrap(); 4096])
                .unwrap(),
        ),
    );
    assert!(d.resident_source(moving).is_none());
}

#[test]
fn unrelated_subtrees_share_transform_move_and_liquify_resident_sources() {
    for operation in 0..3 {
        let (mut a, id) = subtree_seed();
        let (mut b, _) = subtree_seed();
        let before = a.layer(id).unwrap().tiles.clone();
        let depth = a.history_depth();
        match operation {
            0 => {
                a.begin_transform_layers_deferred(&[id]).unwrap();
                b.begin_transform_layers(&[id]).unwrap();
                assert!(a.transform_deferred());
                let source = a.transform_preview().unwrap().source;
                let initial = a.transform_geometry().unwrap();
                for i in 1..=8 {
                    let mut g = initial.clone();
                    g.warp = true;
                    g.points[5][0] += i as f64;
                    g.points[10][1] -= i as f64;
                    a.update_transform(g.clone()).unwrap();
                    b.update_transform(g).unwrap();
                    assert!(Arc::ptr_eq(&source, &a.transform_preview().unwrap().source));
                }
            }
            1 => {
                a.begin_layer_move(id, true).unwrap();
                b.begin_layer_move(id, false).unwrap();
                assert!(a.layer_move_deferred());
                a.update_layer_move(7, -3).unwrap();
                b.update_layer_move(7, -3).unwrap();
            }
            _ => {
                a.begin_liquify_deferred().unwrap();
                b.begin_liquify().unwrap();
                assert!(a.liquify_deferred());
                for d in [&mut a, &mut b] {
                    d.begin_liquify_stroke().unwrap();
                    d.liquify_dab(LiquifyDab {
                        tool: 0,
                        radius: 30.,
                        strength: 0.7,
                        density: 0.5,
                        speed: 1.,
                        pressure_enabled: false,
                        from: InputPoint::new(32., 32., 1.),
                        to: InputPoint::new(39., 29., 1.),
                        elapsed_ms: 16.,
                    })
                    .unwrap();
                    d.end_liquify_stroke().unwrap();
                }
            }
        }
        for (key, tile) in &before {
            assert!(Arc::ptr_eq(tile, &a.layer(id).unwrap().tiles[key]));
        }
        assert_eq!(a.history_depth(), depth);
        for d in [&mut a, &mut b] {
            match operation {
                0 => {
                    d.commit_transform().unwrap();
                }
                1 => {
                    d.commit_layer_move(7, -3).unwrap();
                }
                _ => {
                    d.commit_liquify().unwrap();
                }
            }
        }
        for y in 0..96 {
            assert_eq!(
                a.snapshot().read_row(0, y, 128).unwrap(),
                b.snapshot().read_row(0, y, 128).unwrap()
            );
        }
        assert_eq!(a.history_depth(), b.history_depth());
        a.undo().unwrap();
        a.redo().unwrap();
        assert_eq!(a.pixel(40, 40), b.pixel(40, 40));
    }
}
#[test]
fn liquify_nested_source_rejects_masked_translucent_and_backdrop_dependent_ancestors() {
    for case in 0..7 {
        let mut d = seed();
        let id = d.active_layer;
        let group = d.group_layer(id, "ancestor").unwrap();
        let at = d.layer_index(group).unwrap();
        match case {
            0 => {
                let mask = d.add_mask(group).unwrap();
                let at = d.layer_index(mask).unwrap();
                d.layers[at].tiles.insert(
                    TileCoord::from_signed(0, 0),
                    Arc::new(
                        Tile::from_pixels(vec![
                            Pixel::from_straight([0., 0., 0., 1.]).unwrap();
                            4096
                        ])
                        .unwrap(),
                    ),
                );
            }
            1 => d.layers[at].properties.opacity = 0.5,
            2 => d.layers[at].appearance.fill = 0.5,
            3 => d.layers[at].appearance.blend = crate::BlendMode::Multiply,
            4 => d.layers[at].clipped = true,
            5 => {
                let mask = d.add_mask(id).unwrap();
                let at = d.layer_index(mask).unwrap();
                d.layers[at].tiles.insert(
                    TileCoord::from_signed(0, 0),
                    Arc::new(
                        Tile::from_pixels(vec![
                            Pixel::from_straight([0., 0., 0., 1.]).unwrap();
                            4096
                        ])
                        .unwrap(),
                    ),
                );
            }
            _ => {
                d.layers[at].appearance.blend = crate::BlendMode::Normal;
                let at = d.layer_index(id).unwrap();
                d.layers[at].appearance.blend = crate::BlendMode::Multiply;
            }
        }
        d.set_active_layer(id).unwrap();
        d.begin_liquify_deferred().unwrap();
        assert!(
            !d.liquify_deferred(),
            "case {case} must preserve pixel fallback"
        );
        d.cancel_liquify().unwrap();
    }
}
#[test]
fn deferred_drag_keeps_pixels_and_sources_until_commit_and_matches_pixel_path() {
    for case in 0..36 {
        let tool = case % 4;
        let selected = (case / 4) % 3;
        let context = case / 12;
        let mut a = seed();
        let mut b = seed();
        let id = a.active_layer;
        if context > 0 {
            for d in [&mut a, &mut b] {
                let mut target = id;
                for _ in 0..2 {
                    target = d.group_layer(target, "ancestor").unwrap();
                    let at = d.layer_index(target).unwrap();
                    d.layers[at].appearance.blend = if context == 1 {
                        crate::BlendMode::Normal
                    } else {
                        crate::BlendMode::PassThrough
                    };
                }
                d.set_active_layer(id).unwrap();
            }
        }
        if selected > 0 {
            let shape = crate::SelectionShape::polygon(
                vec![[5., -8.], [110., 10.], [105., 110.]],
                true,
                if selected == 1 { 0. } else { 2. },
            )
            .unwrap();
            let selection = crate::Selection::default()
                .apply_shape(Some(shape), crate::SelectionOperation::Replace, 128, 96)
                .unwrap();
            for d in [&mut a, &mut b] {
                d.set_selection(selection.clone()).unwrap();
            }
        }
        let original = a.layer(id).unwrap().clone();
        let hierarchy = a
            .layers
            .iter()
            .map(|l| (l.id, l.parent))
            .collect::<Vec<_>>();
        let counter = Arc::new(Count::default());
        a.set_compute_executor(counter.clone()).unwrap();
        a.begin_liquify_deferred().unwrap();
        b.begin_liquify().unwrap();
        assert!(a.liquify_deferred());
        let source = a.liquify_preview().unwrap().source;
        assert_eq!(source.selected, selected > 0);
        assert!(
            source.bounds[0] < 0,
            "off-canvas source must remain available"
        );
        let initial = a.liquify_preview().unwrap().vertices;
        for d in [&mut a, &mut b] {
            d.begin_liquify_stroke().unwrap();
            let mut dab = LiquifyDab {
                tool: 0,
                radius: if selected > 0 { 64. } else { 7500. },
                strength: 0.7,
                density: 0.8,
                speed: 1.,
                pressure_enabled: false,
                from: InputPoint::new(40., 40., 1.),
                to: InputPoint::new(57., 44., 1.),
                elapsed_ms: 16.,
            };
            d.liquify_dab(dab).unwrap();
            dab.tool = tool;
            dab.from = dab.to;
            dab.to = InputPoint::new(61., 47., 1.);
            d.liquify_dab(dab).unwrap();
            d.end_liquify_stroke().unwrap();
        }
        assert_eq!(
            counter.remaps.load(Ordering::Relaxed),
            0,
            "drag must execute only mesh operators"
        );
        assert!(a
            .layer(id)
            .unwrap()
            .tiles
            .iter()
            .all(|(k, t)| Arc::ptr_eq(t, &original.tiles[k])));
        let warped = a.liquify_preview().unwrap();
        assert!(Arc::ptr_eq(&source, &warped.source));
        assert!(
            initial != warped.vertices,
            "case {case} must deform the mesh"
        );
        a.undo_liquify().unwrap();
        assert_eq!(a.liquify_preview().unwrap().vertices, initial);
        a.redo_liquify().unwrap();
        assert_eq!(a.liquify_preview().unwrap().vertices, warped.vertices);
        assert_eq!(counter.remaps.load(Ordering::Relaxed), 0);
        a.commit_liquify().unwrap();
        b.commit_liquify().unwrap();
        assert!(counter.remaps.load(Ordering::Relaxed) > 0);
        assert_eq!(
            a.layers
                .iter()
                .map(|l| (l.id, l.parent))
                .collect::<Vec<_>>(),
            hierarchy
        );
        let keys = a
            .layer(id)
            .unwrap()
            .tiles
            .keys()
            .chain(b.layer(id).unwrap().tiles.keys())
            .copied()
            .collect::<BTreeSet<_>>();
        for key in keys {
            assert_eq!(
                a.layer(id)
                    .unwrap()
                    .tiles
                    .get(&key)
                    .map(|t| t.try_pixels().unwrap().to_vec()),
                b.layer(id)
                    .unwrap()
                    .tiles
                    .get(&key)
                    .map(|t| t.try_pixels().unwrap().to_vec())
            );
        }
        assert_eq!(a.history_depth(), b.history_depth());
        a.undo().unwrap();
        assert_eq!(a.pixel(32, 32), original.canvas_pixel(32, 32).unwrap());
        a.redo().unwrap();
    }
    let mut d = seed();
    let before = d.snapshot();
    d.begin_liquify_deferred().unwrap();
    d.reset_liquify().unwrap();
    d.cancel_liquify().unwrap();
    assert!(!d.liquify_deferred());
    assert_eq!(d.pixel(32, 32), before.pixel(32, 32));
}
