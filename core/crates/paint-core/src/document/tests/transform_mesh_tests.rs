use super::*;
#[test]
fn cached_mesh_matches_original_map_bits() {
    for side in [96., 1024., 4096.] {
        for mode in 0..4 {
            let mut g = TransformGeometry::rectangle(-137.25, -19.75, side, side * 0.7);
            g.warp = mode < 2;
            if mode == 3 {
                g.points[3][0] += side * 0.17;
                g.points[15][1] += side * 0.11;
            }
            g.points[5][0] += side * if mode == 1 { 1.3 } else { 0.13 };
            g.points[10][1] -= side * 0.21;
            let mesh = TransformMesh::new(&g);
            for y in 0..mesh.rows {
                for x in 0..mesh.columns {
                    let u = x as f64 / (mesh.columns - 1) as f64;
                    let v = y as f64 / (mesh.rows - 1) as f64;
                    let expected = g.map(u, v);
                    let actual = mesh.vertices[(y * mesh.columns + x) as usize];
                    assert_eq!(
                        actual.map(f32::to_bits),
                        [expected[0] as f32, expected[1] as f32, u as f32, v as f32]
                            .map(f32::to_bits)
                    );
                }
            }
        }
    }
}
#[test]
fn shared_edges_tiles_negative_coordinates_and_reversed_winding_have_no_holes() {
    for reflected in [false, true] {
        let mut g = TransformGeometry::rectangle(-16., -16., 128., 96.);
        g.warp = true;
        if reflected {
            for p in &mut g.points {
                p[0] = 96. - p[0];
            }
        }
        let mesh = TransformMesh::new(&g);
        let raster = MeshRaster::new(&mesh, [-16, -16, 112, 80]).unwrap();
        for ty in -1..=1 {
            for tx in -1..=1 {
                let tile = raster.tile_uvs(tx, ty);
                for y in (-16).max(ty * 64)..80.min((ty + 1) * 64) {
                    for x in (-16).max(tx * 64)..112.min((tx + 1) * 64) {
                        let uv = tile[(y.rem_euclid(64) * 64 + x.rem_euclid(64)) as usize];
                        let u = if reflected {
                            (112. - x as f64 - 0.5) / 128.
                        } else {
                            (x as f64 + 16.5) / 128.
                        };
                        assert!(
                            (uv[0] - u).abs() < 1e-6
                                && (uv[1] - (y as f64 + 16.5) / 96.).abs() < 1e-6,
                            "{reflected} {x},{y} {uv:?}"
                        );
                    }
                }
            }
        }
    }
    let mut g = TransformGeometry::rectangle(0., 0., 96., 96.);
    g.warp = true;
    g.points.fill([32., 32.]);
    let raster = MeshRaster::new(&TransformMesh::new(&g), [0, 0, 96, 96]).unwrap();
    assert!(raster.tile_uvs(0, 0).iter().all(|uv| uv[0].is_nan()));
}
