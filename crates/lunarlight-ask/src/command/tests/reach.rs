//! Where a request may lead, and what is said of one that led nowhere.

use std::net::IpAddr;
use std::time::Duration;

use lunarlight_egress::{Egress, Outward, Timeout};
use lunarlight_http::UnansweredKind;
use lunarlight_testkit::FakeResolver;

use super::*;
use crate::command::reach::within;

const INSIDE: &str = "https://git.internal/api/v4/projects/acme%2Fapp/releases?per_page=100";
const QUESTION: [&str; 6] = [
    "forge",
    "releases",
    "gitlab",
    "acme/app",
    "--api",
    "https://git.internal/api/v4",
];

/// The code a run ends with whose requests are held to its policy, where
/// `git.internal` stands for an address of a private network.
fn held(http: &ScriptedHttp, arguments: &[&str]) -> u8 {
    let arguments: Vec<String> = arguments.iter().copied().map(str::to_owned).collect();
    let inside: IpAddr = "10.0.0.5".parse().unwrap();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    run_over(
        &arguments,
        &EnvSecrets::default(),
        &mut io::empty(),
        &mut out,
        &mut err,
        |policy| {
            let resolver = FakeResolver::default().with("git.internal", [inside]);
            Ok::<_, BuildError>(Egress::new(http, resolver, policy))
        },
    )
}

#[test]
fn a_name_that_leads_inside_is_asked_only_where_it_is_named() {
    let http = ScriptedHttp::default();
    assert_eq!(held(&http, &QUESTION), 6, "nothing is sent");
    let elsewhere = [&QUESTION[..], &["--inside", "other.internal"][..]].concat();
    assert_eq!(held(&http, &elsewhere), 6, "nor to a host beside the named");
    http.finish().unwrap();

    let http = answering(INSIDE, "[]");
    let named = [
        &QUESTION[..],
        &["--inside", "other.internal", "--inside", "git.internal"][..],
    ]
    .concat();
    assert_eq!(held(&http, &named), 0);
    http.finish().unwrap();
}

#[test]
fn a_question_is_held_to_the_public_internet_and_to_its_time() {
    let http = answering(INSIDE, "[]");
    let policy = ran(&http, &QUESTION).policy.unwrap();
    assert_eq!(policy.outward, Outward::Only);
    assert_eq!((policy.hosts, policy.redirects), (None, 5));
    assert_eq!(policy.total, Some(Timeout::seconds::<60>()));
    http.finish().unwrap();

    let http = answering(INSIDE, "[]");
    let question = [
        &QUESTION[..],
        &["--inside", "git.internal", "--timeout", "600"][..],
    ]
    .concat();
    let policy = ran(&http, &question).policy.unwrap();
    assert_eq!(policy.outward, Outward::InternalAllowed);
    let hosts = policy.hosts.unwrap();
    assert_eq!(hosts.iter().collect::<Vec<_>>(), ["git.internal"]);
    assert_eq!(policy.total, Some(Timeout::seconds::<600>()));
    http.finish().unwrap();
}

#[test]
fn a_time_or_a_host_that_is_none_is_refused_before_anything_is_asked() {
    let http = ScriptedHttp::default();
    for time in ["0", "601", "1m", "-1", "+5", ""] {
        let question = [&QUESTION[..], &["--timeout", time][..]].concat();
        ran(&http, &question).problem("ASK_USAGE");
    }
    let question = [&QUESTION[..], &["--inside", "https://git.internal"][..]].concat();
    assert_eq!(
        ran(&http, &question).problem("ASK_USAGE")["kind"],
        "not_a_host"
    );
    http.finish().unwrap();
}

#[test]
fn plain_http_is_for_a_named_host_alone() {
    let releases = "http://git.internal/api/v1/repos/acme/app/releases?limit=50";
    let question = [
        "forge",
        "releases",
        "forgejo",
        "acme/app",
        "--api",
        "http://git.internal/api/v1",
    ];
    let http = answering(releases, "[]");
    let named = [&question[..], &["--inside", "git.internal"][..]].concat();
    ran(&http, &named).answer();
    http.finish().unwrap();

    let http = ScriptedHttp::default();
    assert_eq!(
        ran(&http, &question).problem("ASK_USAGE")["kind"],
        "bad_url"
    );
    http.finish().unwrap();
}

#[test]
fn a_request_nothing_answered_is_told_by_how_far_it_got() {
    for (unanswered, code) in [
        (UnansweredKind::Refused, "ASK_KEPT_IN"),
        (UnansweredKind::Unconnected, "ASK_UNREACHED"),
        (UnansweredKind::Broken, "ASK_UNREACHED"),
        (UnansweredKind::TimedOut, "ASK_LATE"),
    ] {
        let http = ScriptedHttp::default().failing(Method::Get, INSIDE, unanswered);
        let problem = ran(&http, &QUESTION).problem(code);
        assert_eq!(problem["kind"], "unanswered");
        assert_eq!(problem.get("answered"), None);
        let said = problem["said"].as_str().unwrap();
        assert!(said.contains("the test says so"), "{said}");
        http.finish().unwrap();
    }
    let http = ScriptedHttp::default();
    let unsendable = [&QUESTION[..], &["--agent", "a\nb"][..]].concat();
    ran(&http, &unsendable).problem("ASK_USAGE");
    // It is refused before it is asked of the script, which keeps none.
    http.finish().unwrap();
}

#[test]
fn a_request_kept_in_says_how_to_name_its_host() {
    let http = ScriptedHttp::default().failing(Method::Get, INSIDE, UnansweredKind::Refused);
    let problem = ran(&http, &QUESTION).problem("ASK_KEPT_IN");
    assert_eq!(problem["means"], "It was not sent.");
    assert!(problem["todo"].as_str().unwrap().contains("--inside"));
    http.finish().unwrap();
}

#[test]
fn a_question_past_its_time_is_late() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let limit = Timeout::new(Duration::from_millis(1)).unwrap();
    let never = std::future::pending::<Result<(), Problem>>();
    let late = runtime.block_on(within(limit, never)).unwrap_err();
    assert_eq!((late.kind(), late.exit()), ("ASK_LATE", 8));
    let done = runtime.block_on(within(limit, std::future::ready(Ok(7))));
    assert_eq!(done, Ok(7));
}

#[test]
fn the_client_of_this_machine_refuses_what_leads_inside() {
    let arguments = ["oci", "tags", "acme/app", "--api", "https://127.0.0.1:1"].map(str::to_owned);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(
        &arguments,
        &EnvSecrets::default(),
        &mut io::empty(),
        &mut out,
        &mut err,
    );
    assert_eq!(code, 6, "{}", String::from_utf8_lossy(&err));
    assert_eq!(out, b"");
}
