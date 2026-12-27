#[test]
fn identical_add_and_intersect_keep_identity_but_graded_subtraction_remains_ordered() {
    let shape = |alpha| {
        let mut shape = SelectionShape::geometry(SelectionKind::Mask, 0., 0., 1., 1., true);
        shape.mask = Some(SelectionMask::from_alpha(1, 1, vec![alpha]).unwrap());
        shape
    };
    let a = shape(192);
    let b = shape(64);
    for operation in [SelectionOperation::Add, SelectionOperation::Intersect] {
        let first = Selection::default()
            .apply(a.clone(), SelectionOperation::Replace, 1, 1)
            .unwrap()
            .apply(b.clone(), operation, 1, 1)
            .unwrap();
        let mut current = first.clone();
        for _ in 0..100 {
            current = current.apply(a.clone(), operation, 1, 1).unwrap();
            current = current.apply(b.clone(), operation, 1, 1).unwrap();
        }
        assert_eq!(current, first);
        assert!(Arc::ptr_eq(&current.steps, &first.steps));
    }
    let first = Selection::default()
        .apply(a.clone(), SelectionOperation::Replace, 1, 1)
        .unwrap();
    let subtracted = first
        .apply(b.clone(), SelectionOperation::Subtract, 1, 1)
        .unwrap()
        .apply(b, SelectionOperation::Subtract, 1, 1)
        .unwrap();
    assert_eq!(subtracted.steps().len(), 3);
    assert!((subtracted.coverage(0.5, 0.5) - 64. / 255.).abs() < 1e-6);
    let restored = subtracted.apply(a, SelectionOperation::Add, 1, 1).unwrap();
    assert_eq!(restored.steps().len(), 4);
    assert!((restored.coverage(0.5, 0.5) - 192. / 255.).abs() < 1e-6);
}
