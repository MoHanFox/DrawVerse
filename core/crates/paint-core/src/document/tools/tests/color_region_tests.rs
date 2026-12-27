use super::*;
use std::{cell::Cell, collections::VecDeque};
#[test]
fn spans_match_four_neighbor_reference_across_tile_edges_and_holes() {
    for (w, h) in [(1, 1), (63, 3), (64, 65), (65, 64), (137, 83)] {
        for pattern in 0..8 {
            let weight = |x: u32, y: u32| {
                let hash = x.wrapping_mul(73856093) ^ y.wrapping_mul(19349663) ^ pattern;
                if x % 7 == 0 || y % 11 == 0 || hash % 5 < 2 {
                    if hash % 2 == 0 {
                        255u8
                    } else {
                        1
                    }
                } else {
                    0
                }
            };
            for (sx, sy) in [(0, 0), (w / 2, h / 2), (w - 1, h - 1)] {
                let reads = Cell::new(0);
                let mut region = RegionDiscovery::new(w, h, |x, y, count| {
                    reads.set(reads.get() + 1);
                    Ok((x..x + count)
                        .map(|x| {
                            let v = weight(x, y);
                            (v, v != 0)
                        })
                        .collect())
                });
                region.contiguous(sx, sy).unwrap();
                let mut expected = vec![false; (w * h) as usize];
                let mut queue = VecDeque::from([(sx, sy)]);
                while let Some((x, y)) = queue.pop_front() {
                    let i = (y * w + x) as usize;
                    if expected[i] || weight(x, y) == 0 {
                        continue;
                    }
                    expected[i] = true;
                    for (x, y) in [
                        (x.wrapping_sub(1), y),
                        (x + 1, y),
                        (x, y.wrapping_sub(1)),
                        (x, y + 1),
                    ] {
                        if x < w && y < h {
                            queue.push_back((x, y));
                        }
                    }
                }
                for y in 0..h {
                    for x in 0..w {
                        let tile = region.tiles.get(&(x / 64, y / 64));
                        let selected = tile.is_some_and(|t| {
                            t.selected[(y % 64) as usize] & (1 << (x % 64)) != 0
                        });
                        assert_eq!(
                            selected,
                            expected[(y * w + x) as usize],
                            "{w}x{h} pattern={pattern} seed={sx},{sy} pixel={x},{y}"
                        );
                        if selected {
                            assert_eq!(
                                tile.unwrap().weights[((y % 64) * 64 + x % 64) as usize],
                                weight(x, y)
                            );
                        }
                    }
                }
                assert!(reads.get() <= region.tiles.len() * 64);
            }
        }
    }
}
#[test]
fn weight_precision_and_connectivity_are_independent() {
    let mut region = RegionDiscovery::new(65, 1, |_, _, count| {
        Ok(vec![(f32::MIN_POSITIVE, true); count as usize])
    });
    region.contiguous(64, 0).unwrap();
    assert_eq!(region.tiles[&(0, 0)].selected[0], u64::MAX);
    assert_eq!(region.tiles[&(0, 0)].weights[0], f32::MIN_POSITIVE);
    assert_eq!(region.tiles[&(1, 0)].selected[0], 1);
}
#[test]
fn tile_budget_is_enforced_before_sampling_or_allocating_another_tile() {
    let mut region =
        RegionDiscovery::new((MAX_FILL_TILES as u32 + 1) * 64, 1, |_, _, count| {
            Ok(vec![(255u8, true); count as usize])
        });
    assert!(matches!(
        region.contiguous(0, 0),
        Err(Error::ResourceLimit(_))
    ));
    assert_eq!(region.tiles.len(), MAX_FILL_TILES);
}
#[test]
fn global_scan_retains_matches_only_on_long_thin_documents() {
    let mut region =
        RegionDiscovery::new((MAX_FILL_TILES as u32 + 1) * 64, 1, |x, _, count| {
            Ok((x..x + count).map(|x| (255u8, x == 0)).collect())
        });
    region.global().unwrap();
    assert_eq!(region.tiles.len(), 1);
    assert_eq!(region.tiles[&(0, 0)].selected[0], 1);
}
