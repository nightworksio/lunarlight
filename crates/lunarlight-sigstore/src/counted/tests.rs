use super::*;

#[test]
fn each_has_a_name_of_its_own() {
    assert_eq!(TimeSource::ALL.map(TimeSource::name), ["authority", "log"]);
    assert_eq!(
        EntryKind::ALL.map(EntryKind::name),
        ["hashedrekord_v1", "hashedrekord_v2", "dsse", "intoto"]
    );
    assert_eq!(
        BundleVersion::ALL.map(BundleVersion::name),
        ["annotations", "0.1", "0.2", "0.3"]
    );
}
