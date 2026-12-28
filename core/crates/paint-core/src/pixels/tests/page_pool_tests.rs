use super::*;
use crate::Pixel;
fn tile(value: f32) -> Arc<Tile> {
    Arc::new(
        Tile::from_pixels(vec![
            Pixel::from_straight([value, 0.2, 0.4, 1.]).unwrap();
            4096
        ])
        .unwrap(),
    )
}
#[test]
fn mixed_coat_survives_eviction_and_reload() {
    let pool = PagePool::new(1, 65552 * 4);
    let background = tile(0.3);
    pool.attach(&background).unwrap();
    let ink = Pixel::from_straight([0.2, 0.9, 0.7, 1.]).unwrap();
    let coat = Arc::new(Tile::coated(
        Tile::reserve_id(), ink, vec![0.4; 4096], background.try_pixels().unwrap(),
    ));
    let expected = ink.scaled(0.4).over(background.pixel(0, 0));
    assert_eq!(coat.pixel(12, 53), expected);
    pool.attach(&coat).unwrap();
    let other = tile(0.6);
    pool.attach(&other).unwrap();
    pool.trim().unwrap();
    assert!(coat.state.lock().unwrap().backing.is_some());
    assert_eq!(coat.try_pixels().unwrap()[53 * 64 + 12], expected);
    assert_eq!(background.pixel(0, 0).components()[0], 0.3);
}
#[test]
fn pins_are_not_evicted_and_scratch_lives_until_last_snapshot_tile() {
    let pool = PagePool::new(1, 65552);
    let a = tile(0.3);
    pool.attach(&a).unwrap();
    let pin = a.try_pixels().unwrap();
    let b = tile(0.4);
    pool.attach(&b).unwrap();
    assert_eq!(pin[0].components()[0], 0.3);
    assert!(a.state.lock().unwrap().resident.is_some());
    drop(pin);
    // Reload b while pinned; a must now acquire its own backing page.
    let pin = b.try_pixels().unwrap();
    pool.trim().unwrap();
    drop(pin);
    let path = pool
        .disk
        .lock()
        .unwrap()
        .file
        .as_ref()
        .unwrap()
        .path()
        .to_owned();
    drop(b);
    drop(pool);
    assert!(path.exists());
    assert_eq!(a.try_pixels().unwrap()[0].components()[0], 0.3);
    drop(a);
    assert!(!path.exists());
}
#[test]
fn freed_blocks_are_reused_without_aliasing_retained_pages() {
    let pool = PagePool::new(1, 65552);
    let a = tile(0.3);
    pool.attach(&a).unwrap();
    let b = tile(0.4);
    pool.attach(&b).unwrap();
    let original = pool.stats().scratch_allocated_bytes;
    assert_eq!(a.try_pixels().unwrap()[0].components()[0], 0.3);
    pool.trim().unwrap();
    drop(a);
    drop(b);
    let allocated = pool.stats().scratch_allocated_bytes;
    assert!(allocated >= original);
    for i in 0..200 {
        let a = tile(i as f32 / 200.);
        pool.attach(&a).unwrap();
        let b = tile(0.8);
        pool.attach(&b).unwrap();
        assert_eq!(a.try_pixels().unwrap()[0].components()[0], i as f32 / 200.);
        drop(a);
        drop(b);
    }
    assert_eq!(pool.stats().scratch_live_bytes, 0);
    assert!(pool.stats().scratch_allocated_bytes <= allocated + 512);
}
#[test]
fn checksum_failure_is_a_storage_error() {
    let pool = PagePool::new(1, 65552);
    let a = tile(0.3);
    pool.attach(&a).unwrap();
    let b = tile(0.4);
    pool.attach(&b).unwrap();
    pool.corrupt_for_test();
    assert!(matches!(a.try_pixels(), Err(Error::Storage(_))));
    assert_eq!(b.try_pixels().unwrap()[0].components()[0], 0.4);
}
#[test]
fn owned_cold_clone_uses_destination_budget_and_releases_source_file() {
    let source = PagePool::new(1, 65552);
    let a = tile(0.3);
    source.attach(&a).unwrap();
    let b = tile(0.4);
    source.attach(&b).unwrap();
    let path = source
        .disk
        .lock()
        .unwrap()
        .file
        .as_ref()
        .unwrap()
        .path()
        .to_owned();
    let copied = Arc::new(a.as_ref().clone());
    let destination = PagePool::new(1, 65552);
    destination.attach(&copied).unwrap();
    let c = tile(0.8);
    destination.attach(&c).unwrap();
    assert!(destination.stats().scratch_live_bytes > 0);
    drop(a);
    drop(b);
    drop(source);
    assert!(!path.exists());
    assert_eq!(copied.try_pixels().unwrap()[0].components()[0], 0.3);
    destination.trim().unwrap();
    assert!(destination.stats().resident_tiles <= 1);
}
#[test]
fn private_edit_re_registers_an_original_acquired_by_a_weak_reader() {
    let pool = PagePool::new(1, 65552);
    let mut current = tile(0.3);
    pool.attach(&current).unwrap();
    let pin = current.try_pixels().unwrap();
    assert!(Tile::can_edit_private(&current));
    // Simulate a reader winning the gap between the eligibility check
    // and make_mut. Both versions must remain accounted and exact.
    let original = Arc::downgrade(&current).upgrade().unwrap();
    drop(pin);
    Tile::edit_private(
        &mut current,
        &pool,
        &[(0, crate::Pixel::from_straight([0.7, 0.2, 0.4, 1.]).unwrap())],
    )
    .unwrap();
    assert_eq!(original.try_pixels().unwrap()[0].components()[0], 0.3);
    assert_eq!(current.try_pixels().unwrap()[0].components()[0], 0.7);
    pool.trim().unwrap();
    assert_eq!(pool.stats().registered_tiles, 2);
    assert!(pool.stats().resident_tiles <= 1);
}
#[test]
fn parallel_readers_and_eviction_preserve_exact_pixels_and_resident_accounting() {
    let pool = PagePool::new(2, 1024 * 1024);
    let tiles: Vec<_> = (0..16)
        .map(|i| {
            let tile = tile(i as f32 / 16.);
            pool.attach(&tile).unwrap();
            tile
        })
        .collect();
    std::thread::scope(|scope| {
        for offset in 0..4 {
            let tiles = &tiles;
            let pool = &pool;
            scope.spawn(move || {
                for i in 0..100 {
                    let n = (i + offset) % 16;
                    assert_eq!(
                        tiles[n].try_pixels().unwrap()[0].components()[0],
                        n as f32 / 16.
                    );
                    pool.trim().unwrap();
                }
            });
        }
    });
    pool.trim().unwrap();
    let actual = tiles
        .iter()
        .filter(|tile| tile.state.lock().unwrap().resident.is_some())
        .count();
    assert_eq!(pool.stats().resident_tiles, actual);
    assert!(actual <= 2);
}
