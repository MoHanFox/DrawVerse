use super::*;
#[test]
fn direct_transform_travel_materializes_only_final_geometry_and_keeps_redo() {
    let mut direct = Document::new(48, 48).unwrap();
    direct
        .begin_stroke(
            Brush {
                radius: 5.,
                ..Default::default()
            },
            InputPoint::new(16., 16., 1.),
        )
        .unwrap();
    direct.end_stroke().unwrap();
    let mut stepped = Document::new(48, 48).unwrap();
    stepped
        .begin_stroke(
            Brush {
                radius: 5.,
                ..Default::default()
            },
            InputPoint::new(16., 16., 1.),
        )
        .unwrap();
    stepped.end_stroke().unwrap();
    direct.begin_transform().unwrap();
    stepped.begin_transform().unwrap();
    let initial = direct.transform_geometry().unwrap();
    for step in 1..=5 {
        let mut geometry = initial.clone();
        for point in &mut geometry.points {
            point[0] += step as f64 * 2.;
        }
        direct.update_transform(geometry.clone()).unwrap();
        direct.checkpoint_transform().unwrap();
        stepped.update_transform(geometry).unwrap();
        stepped.checkpoint_transform().unwrap();
    }
    for target in [0, 5, 1, 4, 0, 5] {
        let revision = direct.revision();
        assert!(direct.select_transform_history(target).unwrap());
        assert_eq!(direct.revision(), revision + 1);
        while stepped.transform_history_depth().unwrap().0 > target {
            stepped.undo_transform().unwrap();
        }
        while stepped.transform_history_depth().unwrap().0 < target {
            stepped.redo_transform().unwrap();
        }
        assert_eq!(direct.transform_geometry(), stepped.transform_geometry());
        assert_eq!(
            direct.transform_history_depth(),
            stepped.transform_history_depth()
        );
        for y in 0..48 {
            for x in 0..48 {
                assert_eq!(direct.pixel(x, y), stepped.pixel(x, y));
            }
        }
    }
    let revision = direct.revision();
    assert!(!direct.select_transform_history(5).unwrap());
    assert!(direct.select_transform_history(6).is_err());
    assert_eq!(direct.revision(), revision);
}
