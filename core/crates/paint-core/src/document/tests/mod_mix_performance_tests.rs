use super::*;
use crate::{
    BlendMode, BrushDynamics, BrushTip, DualBrush, DualMode, PressureControl, PressureCurve,
    SecondaryTip,
};
#[test]
fn saturated_optimization_preserves_all_pixels_operators_and_history() {
    for soft in [false, true] {
        for mode in 0..27 {
            for target in 0..3 {
                for dual in 0..3 {
                    let mut fast = Document::new(32, 32).unwrap();
                    let mut reference = Document::new(32, 32).unwrap();
                    reference.reference_mix_path = true;
                    let tip = BrushTip {
                        hardness: if soft { 0.5 } else { 1. },
                        flow: if soft { 0.25 } else { 1. },
                        pressure_size: false,
                        pressure_flow: false,
                        ..Default::default()
                    };
                    let second =
                        SecondaryTip::new(8., tip, None, BrushDynamics::default()).unwrap();
                    let second = if dual == 2 {
                        second.with_spacing(0.01).unwrap()
                    } else {
                        second
                    };
                    let dynamics = BrushDynamics {
                        pressure_opacity: true,
                        opacity: PressureControl::new(PressureCurve::default(), 0.).unwrap(),
                        color: if soft {
                            crate::ColorDynamics::new(true, 0.2, 0.2, 0.2, 0.2, true, 71)
                                .unwrap()
                        } else {
                            crate::ColorDynamics::default()
                        },
                        ..Default::default()
                    };
                    let definition = BrushDefinition {
                        brush: Brush {
                            radius: 8.,
                            spacing: 0.02,
                            opacity: 0.4,
                            color: Pixel::from_straight([0.4, 0.2, 0.7, 0.75]).unwrap(),
                            ..Default::default()
                        },
                        tip,
                        dynamics,
                        write_blend: BlendMode::from_id(mode).unwrap(),
                        dual: if dual > 0 {
                            DualBrush::new(true, DualMode::Multiply, second)
                        } else {
                            DualBrush::default()
                        },
                        ..Default::default()
                    };
                    for doc in [&mut fast, &mut reference] {
                        doc.begin_stroke(
                            Brush {
                                radius: 30.,
                                color: Pixel::from_straight([0.6, 0.5, 0.3, 0.37]).unwrap(),
                                ..Default::default()
                            },
                            InputPoint::new(16.5, 16.5, 1.),
                        )
                        .unwrap();
                        doc.end_stroke().unwrap();
                        if target == 1 {
                            let mut a = doc.layer(1).unwrap().appearance();
                            a.locks = crate::LOCK_TRANSPARENCY;
                            doc.set_layer_appearance(1, a).unwrap();
                        } else if target == 2 {
                            doc.add_mask(1).unwrap();
                        }
                        doc.begin_brush_stroke(
                            definition.clone(),
                            InputPoint::new(8.5, 16.5, 1.),
                        )
                        .unwrap();
                        if soft {
                            for i in 0..40 {
                                doc.stroke_to(InputPoint::new(
                                    if i % 2 == 0 { 24.5 } else { 8.5 },
                                    16.5,
                                    1.,
                                ))
                                .unwrap();
                            }
                        }
                        for (x, p, eraser) in [
                            (24.5, 1., false),
                            (8.5, 0.25, false),
                            (24.5, 0.8, false),
                            (8.5, 1., true),
                            (24.5, 1., false),
                        ] {
                            let mut point = InputPoint::new(x, 16.5, p);
                            if eraser {
                                point.tool = Tool::Eraser;
                            }
                            doc.stroke_to(point).unwrap();
                        }
                        doc.end_stroke().unwrap();
                    }
                    if soft {
                        assert!(
                            fast.stagnant_mix_skips > 0,
                            "low-flow branch mode={mode} target={target} dual={dual}"
                        );
                    }
                    let pixels = |d: &Document| {
                        d.layers
                            .iter()
                            .map(|layer| {
                                layer
                                    .tiles
                                    .iter()
                                    .map(|(coord, tile)| {
                                        (*coord, tile.try_pixels().unwrap().to_vec())
                                    })
                                    .collect::<Vec<_>>()
                            })
                            .collect::<Vec<_>>()
                    };
                    assert_eq!(
                        pixels(&fast),
                        pixels(&reference),
                        "mode={mode} target={target} dual={dual}"
                    );
                    assert_eq!(fast.history_depth(), reference.history_depth());
                    fast.undo().unwrap();
                    reference.undo().unwrap();
                    assert_eq!(pixels(&fast), pixels(&reference));
                    fast.redo().unwrap();
                    reference.redo().unwrap();
                    assert_eq!(pixels(&fast), pixels(&reference));
                }
            }
        }
    }
}
