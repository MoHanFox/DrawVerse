#[test]
fn buffer_lengths_obey_rust_pointer_offset_limits() {
    assert_eq!(length(0).unwrap(), 0);
    assert_eq!(length(isize::MAX as u64).unwrap(), isize::MAX as usize);
    assert!(length(isize::MAX as u64 + 1).is_err());
    assert!(length(u64::MAX).is_err());
}
