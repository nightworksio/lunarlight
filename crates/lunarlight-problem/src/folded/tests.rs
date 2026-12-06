use super::*;

crate::codes! {
    index: "https://acme.example/errors",
    ACME_E0001 = { status: 503, title: "Closed", docs: "Wait." },
    ACME_E0002 = { status: 404, title: "Missing", docs: "Look again." },
}

fn problem(code: Code, what: &str) -> Problem {
    Problem::new(code, what, "means", "todo")
}

fn counted(folded: &[Repeated]) -> Vec<(&str, &str, usize)> {
    folded
        .iter()
        .map(|one| {
            (
                one.problem().code().as_str(),
                one.problem().what(),
                one.times(),
            )
        })
        .collect()
}

#[test]
fn the_same_problem_is_said_once_with_its_count_in_the_order_first_seen() {
    let folded = folded([
        problem(ACME_E0001, "a"),
        problem(ACME_E0002, "a"),
        problem(ACME_E0001, "a"),
        problem(ACME_E0001, "b"),
        problem(ACME_E0001, "a"),
    ]);
    assert_eq!(
        counted(&folded),
        [
            ("ACME_E0001", "a", 3),
            ("ACME_E0002", "a", 1),
            ("ACME_E0001", "b", 1),
        ]
    );
    let said: Vec<_> = folded.iter().map(Repeated::said).collect();
    assert_eq!(said, [Some("this happened 3 times".to_owned()), None, None]);
}

#[test]
fn the_first_of_the_same_is_kept_as_it_was_reported() {
    // What it means, what to do and the detail do not make two problems
    // different: they follow from what happened, or are for somebody else.
    let first = problem(ACME_E0001, "a").with_detail("first");
    let later = Problem::new(ACME_E0001, "a", "other", "other").with_detail("later");
    let folded = folded([first.clone(), later]);
    assert_eq!(folded.len(), 1);
    assert_eq!(folded[0].problem(), &first);
    assert_eq!(folded[0].times(), 2);
}

#[test]
fn nothing_folds_to_nothing() {
    assert_eq!(folded(Vec::new()), []);
}
