use super::*;
use crate::{
    BrushTip, OutlinePlacement, OutlineWidth, PressureControl, PressureCurve, StrokeTaper,
    TaperEnd,
};

#[test]
fn outline_tail_shape_matches_one_pass_known_final_endpoint() {
    let control = PressureControl::new(PressureCurve::default(), 0.).unwrap();
    let definition = BrushDefinition {
        brush: Brush {
            radius: 7.,
            spacing: 0.3,
            color: Pixel::from_straight([1., 0., 0., 1.]).unwrap(),
            background_color: Pixel::from_straight([0., 0., 1., 1.]).unwrap(),
            ..Default::default()
        },
        tip: BrushTip {
            pressure_size: false,
            pressure_flow: false,
            ..Default::default()
        },
        taper: StrokeTaper::new(
            true,
            TaperEnd::new(15., control.clone(), PressureControl::default()).unwrap(),
            TaperEnd::new(30., control, PressureControl::default()).unwrap(),
        ),
        ..Default::default()
    };
    let points = [
        InputPoint::new(16., 32., 1.),
        InputPoint::new(38., 26., 1.),
        InputPoint::new(64., 32., 1.),
        InputPoint::new(90., 34., 1.),
    ];
    let endpoint: f64 = points
        .windows(2)
        .map(|p| (p[1].x - p[0].x).hypot(p[1].y - p[0].y))
        .sum();
    let settings = StrokeOutline::new(
        true,
        OutlinePlacement::Outside,
        OutlineWidth::default(),
        OutlineSource::SelfBrush,
        true,
    )
    .unwrap();
    let mut actual = Document::new(128, 64).unwrap();
    let mut reference = Document::new(128, 64).unwrap();
    reference.taper_reference_endpoint = Some(endpoint);
    for doc in [&mut actual, &mut reference] {
        doc.begin_outlined_brush_stroke(definition.clone(), points[0], &settings)
            .unwrap();
        for point in &points[1..] {
            doc.stroke_to(*point).unwrap();
        }
        doc.end_stroke().unwrap();
    }
    for y in 0..64 {
        for x in 0..128 {
            assert_eq!(actual.pixel(x, y), reference.pixel(x, y), "pixel {x},{y}");
        }
    }
}
