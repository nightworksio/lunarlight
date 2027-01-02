//! Where the suite's own script is, and what a host of another repository
//! imports from it.

use super::SUITE;

#[test]
fn the_suite_is_the_script_a_host_of_another_repository_asks_the_cases_with() {
    let within = SUITE.strip_prefix(env!("CARGO_MANIFEST_DIR"));
    assert_eq!(within, Some("/tests/hosts.mjs"));
    let script = include_str!("../../../tests/hosts.mjs");
    for export in ["conform", "overHttp", "listening", "said"] {
        let exported = format!("export const {export} =");
        assert!(script.contains(&exported), "{export}");
    }
}
