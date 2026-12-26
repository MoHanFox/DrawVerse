use super::*;
#[test]
fn preview_block_reuse_matches_independent_pixels_exactly() {
    for stride in [2, 4] {
        for cubic in [false, true] {
            let op = RemapOp {
                grid: Grid {
                    origin: [-70, -6],
                    width: 72,
                    height: 38,
                    cell: 2.,
                    vectors: vec![[0.3, -0.7]; 72 * 38],
                },
                source: vec![SourceTile::new(
                    [-1, 0],
                    (0..4096)
                        .map(|i| [(i % 64) as f32 / 128., 0.1, 0.2, 0.7])
                        .collect(),
                )],
                white: [64, 64],
                tiles: vec![[-1, 0], [0, 0]],
                selection: (0..8192).map(|i| (i % 5) as f32 / 4.).collect(),
                stride,
                cubic,
            };
            assert_eq!(
                op.pixels(),
                (0..8192).map(|i| op.pixel(i)).collect::<Vec<_>>()
            );
            if !cubic {
                let mut compact = op.clone();
                compact.selection.clear();
                for v in compact.grid.vectors.iter_mut().take(600) {
                    *v = [0.; 2];
                }
                let full = compact.pixels();
                for (i, pixel) in full.into_iter().enumerate() {
                    let side = 64 / stride as usize;
                    let block = i / 4096 * side * side
                        + (i % 4096 / 64 / stride as usize) * side
                        + i % 64 / stride as usize;
                    let color = compact.block(block);
                    let tile = compact.tiles[i / 4096];
                    let color = if color[3] == -1. {
                        compact.source_at(
                            tile[0] * 64 + (i % 64) as i32,
                            tile[1] * 64 + (i % 4096 / 64) as i32,
                        )
                    } else {
                        color
                    };
                    assert_eq!(
                        color, pixel,
                        "compact preview must preserve identity pixels exactly"
                    );
                }
            }
        }
    }
}
