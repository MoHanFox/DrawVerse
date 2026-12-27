use super::*;
use std::cell::Cell;
#[test]
fn wet_fields_skip_zero_ink_samples_share_coverage_and_keep_cow_sources() {
    let mut doc = Document::new(16, 16).unwrap();
    let run = |doc: &Document,
               geometry: &mut BTreeMap<TileCoord, Arc<Tile>>,
               color: &mut BTreeMap<TileCoord, Arc<Tile>>| {
        let coverage = Cell::new(0);
        let samples = Cell::new(0);
        doc.wet_color_fields(
            geometry,
            color,
            (0., 0., 16., 16.),
            (0, 0),
            1.,
            |x, _| {
                coverage.set(coverage.get() + 1);
                if x < 8. {
                    0.
                } else {
                    0.25
                }
            },
            |_, _| {
                samples.set(samples.get() + 1);
                Pixel::WHITE
            },
            (None, false),
        )
        .unwrap();
        (coverage.get(), samples.get())
    };
    let mut geometry = BTreeMap::new();
    let mut color = BTreeMap::new();
    assert_eq!(run(&doc, &mut geometry, &mut color), (256, 128));
    let old_geometry = geometry.clone();
    let old_color = color.clone();
    let old_pixels = old_color.values().next().unwrap().try_pixels().unwrap();
    let mut reference_geometry = geometry.clone();
    let mut reference_color = color.clone();
    assert_eq!(run(&doc, &mut geometry, &mut color), (256, 128));
    assert_eq!(
        old_color.values().next().unwrap().try_pixels().unwrap(),
        old_pixels
    );
    assert_ne!(
        color.values().next().unwrap().try_pixels().unwrap(),
        old_pixels
    );
    doc.reference_wet_fields = true;
    assert_eq!(
        run(&doc, &mut reference_geometry, &mut reference_color),
        (512, 256)
    );
    for (a, b) in [(&geometry, &reference_geometry), (&color, &reference_color)] {
        for (coord, tile) in a {
            assert_eq!(tile.try_pixels().unwrap(), b[coord].try_pixels().unwrap());
        }
    }
    assert_ne!(
        old_geometry.values().next().unwrap().try_pixels().unwrap(),
        geometry.values().next().unwrap().try_pixels().unwrap()
    );
}
