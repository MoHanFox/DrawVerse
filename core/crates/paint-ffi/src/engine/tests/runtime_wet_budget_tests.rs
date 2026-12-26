use super::*;
#[test]
fn wet_budget_counts_owners_after_external_tokens_are_destroyed() {
    let mut registry = Registry::default();
    let mut retained = Vec::new();
    for _ in 0..64 {
        let handle = registry.create_wet_tool().unwrap();
        retained.push(registry.wet_tool(handle).unwrap());
        registry.destroy_wet_tool(handle).unwrap();
        assert!(registry.wet_tool(handle).is_err());
    }
    assert_eq!(
        registry.create_wet_tool().unwrap_err().status,
        PAINT_LIMIT_EXCEEDED
    );
    retained.pop();
    let handle = registry.create_wet_tool().unwrap();
    registry.destroy_wet_tool(handle).unwrap();
    drop(retained);
    let handle = registry.create_wet_tool().unwrap();
    registry.destroy_wet_tool(handle).unwrap();
}
