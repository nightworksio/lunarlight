use std::cell::RefCell;

use super::*;

fn vars(pairs: &[(&str, &str)]) -> Variables {
    Variables::of(pairs.iter().copied())
}

fn everywhere(_: &str) -> bool {
    true
}

fn nowhere(_: &str) -> bool {
    false
}

#[test]
fn an_empty_variable_is_missing() {
    let vars = vars(&[("A", "1"), ("B", "")]);
    assert_eq!(vars.missing(&["A", "B", "C"]), ["B", "C"]);
    assert_eq!(vars.missing(&["A"]), Vec::<&str>::new());
    assert_eq!(vars.expose("A"), Some("1"));
    assert_eq!(vars.expose("B"), None);
    assert_eq!(vars.expose("C"), None);
}

#[test]
fn variables_show_their_names_alone() {
    let vars = Variables::of([("TOKEN".to_owned(), "hunter2".to_owned())]);
    let shown = format!("{vars:?}");
    assert_eq!(shown, r#"Variables(["TOKEN"])"#);
    let gate = format!("{:?}", Gate::new(&vars, &everywhere));
    assert!(!gate.contains("hunter2"), "{gate}");
    assert!(
        gate.contains("TOKEN") && gate.contains("strict: false"),
        "{gate}"
    );
    assert_eq!(
        Variables::default(),
        Variables::of(Vec::<(String, String)>::new())
    );
}

const CHECK: Check<'static> = Check {
    name: "service::delivers",
    needs: &["TOKEN", "CHANNEL"],
    hosts: &["api.example", "files.example"],
};

#[test]
fn a_check_runs_where_its_variables_are_set_and_its_hosts_reached() {
    let set = vars(&[("TOKEN", "t"), ("CHANNEL", "c")]);
    assert_eq!(Gate::new(&set, &everywhere).verdict(&CHECK), Verdict::Run);
    assert_eq!(Verdict::Run.to_string(), "runs");
    let strict = Gate::new(&set, &everywhere).strict(true);
    assert_eq!(strict.verdict(&CHECK), Verdict::Run);
}

#[test]
fn a_check_is_skipped_naming_each_variable_it_misses_and_asks_no_host() {
    let asked = RefCell::new(Vec::new());
    let reachable = |host: &str| {
        asked.borrow_mut().push(host.to_owned());
        true
    };
    let partial = vars(&[("CHANNEL", "c")]);
    let verdict = Gate::new(&partial, &reachable).verdict(&CHECK);
    assert_eq!(
        verdict,
        Verdict::Skip(Missing {
            vars: vec!["TOKEN"],
            hosts: vec![],
        })
    );
    assert_eq!(verdict.to_string(), "skipped: TOKEN not set");
    assert!(
        asked.borrow().is_empty(),
        "no host is asked without credentials"
    );
    let none = Gate::new(&Variables::default(), &reachable).verdict(&CHECK);
    assert_eq!(none.to_string(), "skipped: TOKEN, CHANNEL not set");
}

#[test]
fn a_check_is_skipped_naming_each_host_it_cannot_reach() {
    let set = vars(&[("TOKEN", "t"), ("CHANNEL", "c")]);
    let only_api = |host: &str| host == "api.example";
    let verdict = Gate::new(&set, &only_api).verdict(&CHECK);
    assert_eq!(
        verdict,
        Verdict::Skip(Missing {
            vars: vec![],
            hosts: vec!["files.example"],
        })
    );
    assert_eq!(verdict.to_string(), "skipped: files.example not reachable");
    let unreached = Gate::new(&set, &nowhere).verdict(&CHECK);
    assert_eq!(
        unreached.to_string(),
        "skipped: api.example, files.example not reachable"
    );
    let both = Missing {
        vars: vec!["TOKEN"],
        hosts: vec!["api.example"],
    };
    assert_eq!(both.to_string(), "TOKEN not set; api.example not reachable");
}

#[test]
fn a_strict_gate_refuses_what_it_would_skip() {
    let unset = Variables::default();
    let gate = Gate::new(&unset, &everywhere).strict(true);
    let verdict = gate.verdict(&CHECK);
    assert_eq!(
        verdict,
        Verdict::Refuse(Missing {
            vars: vec!["TOKEN", "CHANNEL"],
            hosts: vec![],
        })
    );
    assert_eq!(
        verdict.to_string(),
        "cannot run, and must: TOKEN, CHANNEL not set"
    );
    let lenient = gate.strict(false).verdict(&CHECK);
    assert!(matches!(lenient, Verdict::Skip(_)), "{lenient:?}");
}

#[test]
fn each_check_is_told_as_it_ended() {
    let checks = [
        Check {
            name: "a::ran",
            needs: &["A"],
            hosts: &[],
        },
        Check {
            name: "a::broke",
            needs: &["A"],
            hosts: &[],
        },
        Check {
            name: "b::unset",
            needs: &["A", "B"],
            hosts: &[],
        },
        Check {
            name: "a::filtered",
            needs: &["A"],
            hosts: &[],
        },
    ];
    let vars = vars(&[("A", "1")]);
    let gate = Gate::new(&vars, &everywhere);
    let finished = |name: &str| match name {
        "a::ran" => Some(true),
        "a::broke" => Some(false),
        _ => None,
    };
    let told: Vec<(&str, Outcome<'_>)> = checks
        .iter()
        .map(|check| (check.name, outcome(&gate, check, finished(check.name))))
        .collect();
    assert_eq!(
        told,
        [
            ("a::ran", Outcome::Passed),
            ("a::broke", Outcome::Failed),
            (
                "b::unset",
                Outcome::Skipped(Missing {
                    vars: vec!["B"],
                    hosts: vec![],
                })
            ),
            ("a::filtered", Outcome::NotRun),
        ]
    );
    assert_eq!(
        summary("live checks", &told),
        "## live checks\n\n| Check | Outcome |\n|-------|---------|\n\
         | `a::ran` | passed |\n| `a::broke` | **failed** |\n\
         | `b::unset` | skipped: B not set |\n| `a::filtered` | not run: filtered out |\n\n"
    );
    let strict = Gate::new(&vars, &everywhere).strict(true);
    assert_eq!(outcome(&strict, &checks[2], None), Outcome::Failed);
}
