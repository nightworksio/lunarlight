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

#[test]
fn a_report_counts_another_s_and_says_what_is_beyond_one() {
    let counted = |rules: &[&str]| {
        let mut report = Report::default();
        for rule in rules {
            report.add(rule);
        }
        report
    };
    let both = counted(&["key:token", "known", "known", "shape:jwt"]);
    let name = counted(&["known", "shape:jwt", "shape:pem"]);
    let beyond = both.beyond(&name);
    assert_eq!(beyond, counted(&["key:token", "known"]));
    assert!(name.beyond(&name).is_empty());
    let mut all = name.clone();
    all.add_all(&beyond);
    assert_eq!(
        all.iter().collect::<Vec<_>>(),
        [
            ("key:token", 1),
            ("known", 2),
            ("shape:jwt", 1),
            ("shape:pem", 1)
        ]
    );
}
