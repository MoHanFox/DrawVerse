use super::*;

fn field(key: TileCoord, value: f32) -> Field {
    [(key, Arc::new(vec![[value, -value]; 4096]))].into()
}

#[test]
fn references_preserve_bits_and_identity_and_cannot_be_modified_by_later_edits() {
    let key = TileCoord::from_signed(-3, 7);
    let before = field(key, -0.);
    let mut after = field(key, f32::from_bits(1));
    let history =
        FieldHistory::capture(&[key], &before, &after, 100_000, ScratchSpace::system())
            .unwrap();
    assert!(matches!(history.0, Backing::References(_)));
    let saved = after[&key].clone();
    Arc::make_mut(after.get_mut(&key).unwrap())[0] = [17., 19.];
    history.restore(&mut after, true).unwrap();
    assert!(Arc::ptr_eq(&after[&key], &saved));
    assert_eq!(after[&key][0].map(f32::to_bits), [1, 0x80000001]);
    history.restore(&mut after, false).unwrap();
    assert!(Arc::ptr_eq(&after[&key], &before[&key]));
    assert_eq!(after[&key][0].map(f32::to_bits), [0x80000000, 0]);
}

#[test]
fn budget_counts_capacity_and_both_sides_and_falls_back_without_losing_data() {
    let key = TileCoord::from_signed(0, 0);
    let before = field(key, 1.);
    let mut after = field(key, 2.);
    let bytes = 128 + size_of::<Change>() + 2 * (64 + 4096 * 8);
    for (limit, referenced) in [(bytes, true), (bytes - 1, false), (0, false)] {
        let history =
            FieldHistory::capture(&[key], &before, &after, limit, ScratchSpace::system())
                .unwrap();
        assert_eq!(matches!(history.0, Backing::References(_)), referenced);
        assert_eq!(history.disk_bytes() > 0, limit == 0);
        let mut restored = Field::new();
        history.restore(&mut restored, false).unwrap();
        assert_eq!(restored, before);
        history.restore(&mut restored, true).unwrap();
        assert_eq!(restored, after);
    }
    Arc::make_mut(after.get_mut(&key).unwrap()).reserve_exact(4096);
    let history =
        FieldHistory::capture(&[key], &before, &after, bytes, ScratchSpace::system()).unwrap();
    assert!(matches!(history.0, Backing::Encoded(_)));
}

#[test]
fn inserted_and_removed_tiles_restore_on_either_backing() {
    let keys = [TileCoord::from_signed(-1, -2), TileCoord::from_signed(3, 4)];
    let before = field(keys[0], 1.);
    let after = field(keys[1], 2.);
    for limit in [0, usize::MAX] {
        let history =
            FieldHistory::capture(&keys, &before, &after, limit, ScratchSpace::system())
                .unwrap();
        let mut restored = after.clone();
        history.restore(&mut restored, false).unwrap();
        assert_eq!(restored, before);
        history.restore(&mut restored, true).unwrap();
        assert_eq!(restored, after);
    }
}

#[test]
fn references_validate_both_sides_before_capture() {
    let key = TileCoord::from_signed(0, 0);
    let valid = field(key, 0.);
    for value in [f32::NAN, f32::INFINITY, -2_000_001., 2_000_001.] {
        let invalid = field(key, value);
        for (before, after) in [(&valid, &invalid), (&invalid, &valid)] {
            assert!(matches!(
                FieldHistory::capture(
                    &[key],
                    before,
                    after,
                    usize::MAX,
                    ScratchSpace::system(),
                ),
                Err(Error::HistoryStorage(_))
            ));
        }
    }
    let invalid = [(key, Arc::new(vec![[0.; 2]; 4095]))].into();
    assert!(FieldHistory::capture(
        &[key],
        &valid,
        &invalid,
        usize::MAX,
        ScratchSpace::system(),
    )
    .is_err());
}

#[test]
fn mixed_backings_restore_in_order_and_release_unreferenced_arrays() {
    let keys = [TileCoord::from_signed(-2, 0), TileCoord::from_signed(3, -1)];
    let initial = field(keys[0], 1.);
    let middle = field(keys[1], 2.);
    let final_field = field(keys[0], 3.);
    let weak = Arc::downgrade(&middle[&keys[1]]);
    let first =
        FieldHistory::capture(&keys, &initial, &middle, usize::MAX, ScratchSpace::system())
            .unwrap();
    let second =
        FieldHistory::capture(&keys, &middle, &final_field, 0, ScratchSpace::system()).unwrap();
    assert!(matches!(first.0, Backing::References(_)));
    assert!(second.disk_bytes() > 0);
    let mut restored = final_field.clone();
    second.restore(&mut restored, false).unwrap();
    first.restore(&mut restored, false).unwrap();
    assert_eq!(restored, initial);
    first.restore(&mut restored, true).unwrap();
    assert_eq!(restored, middle);
    second.restore(&mut restored, true).unwrap();
    assert_eq!(restored, final_field);
    drop(middle);
    assert!(weak.upgrade().is_some());
    drop(first);
    assert!(weak.upgrade().is_none());
}
