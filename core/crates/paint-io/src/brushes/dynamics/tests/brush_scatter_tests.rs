use super::*;

#[test]
fn old_json_omits_controls_and_round_trips_unchanged() {
    let bytes = br#"{"enabled":true,"amount":2,"bothAxes":true,"count":4,"countJitter":0.25,"seed":"0000000000000007"}"#;
    let parameters: ScatterParameters = serde_json::from_slice(bytes).unwrap();
    assert!(!parameters.has_controls());
    let encoded = serde_json::to_vec(&parameters).unwrap();
    assert!(!String::from_utf8_lossy(&encoded).contains("Control"));
    let again: ScatterParameters = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(again.core(), parameters.core());
}

#[test]
fn controls_serialize_without_off_fields_and_restore_core_values() {
    let scatter = ScatterDynamics::new(true, 2., true, 4, 0.25, 7)
        .unwrap()
        .with_controls(
            ScatterControl::new(ScatterControlSource::Pressure, 0.25, 0).unwrap(),
            ScatterControl::new(ScatterControlSource::Fade, 0.5, 12).unwrap(),
        )
        .unwrap();
    let parameters = ScatterParameters::from_core(scatter);
    let encoded = serde_json::to_vec(&parameters).unwrap();
    let text = String::from_utf8_lossy(&encoded);
    assert!(text.contains("\"amountControl\""));
    assert!(text.contains("\"countControl\""));
    assert!(text.contains("\"fadeSteps\":12"));
    let restored: ScatterParameters = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(restored.core(), scatter);
    assert_eq!(
        restored.core().amount_control().source(),
        ScatterControlSource::Pressure
    );
    assert_eq!(restored.core().count_control().fade_steps(), 12);
}

#[test]
fn invalid_control_json_is_rejected() {
    for control in [
        r#"{"source":"pressure","minimum":-0.1}"#,
        r#"{"source":"fade","minimum":0,"fadeSteps":0}"#,
        r#"{"source":"pressure","minimum":0,"fadeSteps":2}"#,
        r#"{"source":"unknown","minimum":0}"#,
    ] {
        let text = format!(
            r#"{{"enabled":true,"amount":1,"bothAxes":false,"count":2,"countJitter":0,"seed":"0000000000000000","amountControl":{control}}}"#
        );
        assert!(
            serde_json::from_str::<ScatterParameters>(&text).is_err(),
            "{text}"
        );
    }
}
