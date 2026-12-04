use super::*;

/// Held over the whole registry, so that a newer one with a replacement that
/// is itself replaced is noticed when it is taken.
#[test]
fn no_replacement_is_itself_replaced() {
    let mut read = 0;
    for (kind, before) in [("tag", ""), ("language", ""), ("region", "en-")] {
        for (old, _) in registry::replacements(kind) {
            let canonical = format!("{before}{old}").parse::<Tag>().unwrap().canonical();
            assert_eq!(canonical.canonical(), canonical, "{old}");
            read += 1;
        }
    }
    assert!(read > 100, "{read}");
}
