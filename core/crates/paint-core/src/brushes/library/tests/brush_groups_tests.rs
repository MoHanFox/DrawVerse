use super::*;
#[test]
fn groups_revision_exhaustion_preserves_candidates_and_allows_true_noops() {
    let group = "12345678-1234-4234-8234-000000000001";
    let user = "12345678-1234-4234-8234-000000000002";
    let mut catalog = BrushCatalog::default();
    catalog
        .create_group(group.into(), "group".into(), None, 0)
        .unwrap();
    catalog
        .import_into_group(
            vec![BrushPreset::new(user.into(), "user".into(), Default::default()).unwrap()],
            Some(group),
        )
        .unwrap();
    catalog.revision = u64::MAX;
    let before = catalog.clone();
    let organization = catalog.organization();
    let captured = catalog.selected();
    let empty = BrushOrganization::new(vec![], vec![]).unwrap();
    catalog.import_organized(vec![], empty, None, 0).unwrap();
    let folder = "12345678-1234-4234-8234-000000000004";
    let incoming = BrushOrganization::new(
        vec![BrushCatalogItem::Group(folder.into())],
        vec![BrushGroup::new(folder.into(), "empty".into(), vec![]).unwrap()],
    )
    .unwrap();
    assert!(catalog.import_organized(vec![], incoming, None, 0).is_err());
    catalog.set_organization((*organization).clone()).unwrap();
    catalog.rename_group(group, " group ".into()).unwrap();
    assert!(catalog.remove_group(group, true).is_err());
    assert!(catalog.remove(user).is_err());
    assert!(catalog
        .save_copy("12345678-1234-4234-8234-000000000003".into(), "copy".into())
        .is_err());
    assert!(catalog
        .move_catalog_item(BrushCatalogItem::Preset(user.into()), None, 0)
        .is_err());
    assert_eq!(catalog.revision, u64::MAX);
    assert_eq!(catalog.ids(), before.ids());
    assert!(Arc::ptr_eq(&catalog.organization(), &organization));
    assert!(Arc::ptr_eq(&catalog.selected(), &captured));
}
