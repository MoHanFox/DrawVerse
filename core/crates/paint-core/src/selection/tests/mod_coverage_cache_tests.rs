use super::*;
#[test]
fn spaced_polygon_rows_match_scalar_samples_for_meshes_and_previews() {
    for feather in [0., 2., 8.] {
        for antialias in [false, true] {
            let shape = SelectionShape::polygon(
                vec![[-3., -2.], [80., 4.], [5., 65.], [70., 72.], [10., -2.]],
                antialias,
                feather,
            )
            .unwrap();
            let mut selection = Selection::default()
                .apply_shape(Some(shape), SelectionOperation::Replace, 128, 96)
                .unwrap();
            selection = selection
                .apply_shape(
                    Some(SelectionShape::geometry(
                        SelectionKind::Ellipse,
                        15.,
                        10.,
                        42.,
                        40.,
                        true,
                    )),
                    SelectionOperation::Subtract,
                    128,
                    96,
                )
                .unwrap();
            for spacing in [0.25, 1., 2., 8.5, 128.] {
                for y in [-2., 0.5, 4., 10.5, 35.5, 65., 72., 95.5] {
                    let mut row = vec![0.; 128];
                    selection.coverage_samples(-10.5, y, spacing, &mut row);
                    for (i, value) in row.iter().enumerate() {
                        let expected = selection.coverage(-10.5 + i as f64 * spacing, y);
                        assert!(
                            (value - expected).abs() < 1e-6,
                            "{feather} {antialias} {spacing} {y} {i}: {value} != {expected}"
                        );
                    }
                }
            }
        }
    }
}
#[test]
fn cache_reuses_blocks_bounds_memory_and_invalidates_only_with_selection_identity() {
    let triangle =
        SelectionShape::polygon(vec![[0., 0.], [80., 0.], [0., 80.]], true, 4.).unwrap();
    let selection = Selection::default()
        .apply(triangle, SelectionOperation::Replace, 1000000, 1000000)
        .unwrap();
    let mut cache = SelectionCoverageCache::default();
    let first = cache.block(&selection, 0, 10, true);
    let hit = cache.block(&selection, 0, 10, true);
    assert!(Arc::ptr_eq(&first, &hit));
    let row = cache.row(&selection, -5, 10, 64);
    for (i, &value) in row.iter().enumerate() {
        assert!((value - selection.coverage(-4.5 + i as f64, 10.5)).abs() < 1e-6);
    }
    let corner = cache.corner_row(&selection, -5, 10, 64);
    for (i, &value) in corner.iter().enumerate() {
        assert!((value - selection.coverage(-5. + i as f64, 10.)).abs() < 1e-6);
    }
    assert!(!Arc::ptr_eq(&first, &cache.block(&selection, 0, 10, false)));
    for y in 100..(100 + MAX_COVERAGE_BLOCKS as i64) {
        cache.row(&selection, 0, y, 64);
    }
    assert_eq!(cache.blocks.len(), MAX_COVERAGE_BLOCKS);
    assert_eq!(cache.order.len(), MAX_COVERAGE_BLOCKS);
    assert!(!cache.blocks.contains_key(&(0, 10, true)));
    let inverted = selection.inverted(1000000, 1000000).unwrap();
    let reverse = cache.block(&inverted, 0, 10, true);
    assert_eq!(cache.blocks.len(), 1);
    for (a, b) in first.iter().zip(reverse.iter()) {
        assert!((a + b - 1.).abs() < 1e-6);
    }
    let restored = cache.block(&selection, 0, 10, true);
    assert_eq!(&*first, &*restored);
    assert!(!Arc::ptr_eq(&first, &restored));
    cache.clear();
    assert!(cache.blocks.is_empty() && cache.order.is_empty() && cache.identity.is_none());
}
