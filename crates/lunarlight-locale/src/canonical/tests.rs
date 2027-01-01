use super::*;

/// Held over the whole registry, so that a newer one with a replacement that
/// is itself replaced is noticed when it is taken.
#[test]
fn no_replacement_is_itself_replaced() {
    let mut read = 0;
    for (among, before) in [
        (registry::TAGS, ""),
        (registry::LANGUAGES, ""),
        (registry::REGIONS, "en-"),
    ] {
        for (old, _) in among.split(' ').filter_map(|word| word.split_once('=')) {
            let canonical = format!("{before}{old}").parse::<Tag>().unwrap().canonical();
            assert_eq!(canonical.canonical(), canonical, "{old}");
            read += 1;
        }
    }
    assert!(read > 100, "{read}");
}
