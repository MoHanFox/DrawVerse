use super::*;
#[test]
fn storage_failure_is_atomic() {
    let mut doc = Document::with_options(
        128,
        128,
        DocumentOptions {
            max_history_bytes: 2 * TILE_BYTES + 256,
            max_resident_tiles: 1,
            ..DocumentOptions::default()
        },
    )
    .unwrap();
    let options = BucketFill {
        x: 0,
        y: 0,
        color: Pixel::WHITE,
        opacity: 1.,
        tolerance: 0,
        antialias: true,
        contiguous: true,
        all_layers: false,
    };
    crate::page_pool::fail_writes_for_test(true);
    let result = doc.bucket_fill(options);
    crate::page_pool::fail_writes_for_test(false);
    assert!(result.is_err());
    assert_eq!(doc.revision(), 0);
    assert_eq!(doc.history_depth(), (0, 0));
    assert_eq!(doc.pixel(0, 0), Pixel::TRANSPARENT);
    assert!(doc.bucket_fill(options).unwrap());
    doc.undo().unwrap();
    assert_eq!(doc.pixel(63, 63), Pixel::TRANSPARENT);
    doc.redo().unwrap();
    assert_eq!(doc.pixel(63, 63), Pixel::WHITE);
}
