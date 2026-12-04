use super::*;

#[test]
fn a_report_counts_each_rule() {
    let mut report = Report::default();
    assert!(report.is_empty());
    assert_eq!(report.total(), 0);

    report.add("shape:jwt");
    report.add("key:token");
    report.add("shape:jwt");

    assert!(!report.is_empty());
    assert_eq!(report.total(), 3);
    assert_eq!(report.count("shape:jwt"), 2);
    assert_eq!(report.count("known"), 0);
    assert_eq!(
        report.iter().collect::<Vec<_>>(),
        [("key:token", 1), ("shape:jwt", 2)]
    );
    assert_eq!(
        serde_json::to_string(&report).unwrap(),
        r#"{"key:token":1,"shape:jwt":2}"#
    );
}
