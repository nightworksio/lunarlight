//! The bounds, the addresses and the names the twins in other languages
//! hold themselves to, written into `tables.json` for their tests to read:
//! each time in whole seconds, as the twins count one, and each closed set
//! of names in the order its variants are declared.

use std::time::Duration;

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{
    AGENT, APP_JWT_BACKDATED, APP_JWT_LASTS, AlertState, AlertTool, CODEBERG_API, CheckKind,
    CheckState, DeploymentState, EntryKind, EventKind, FORGEJO_PAGE, GITHUB_API, GITHUB_MEDIA,
    GITHUB_PUSHED, GITHUB_VERSION, GITLAB_API, GRAPHQL_RATE_LIMITED, GRAPHQL_RATE_LIMITED_AT,
    IssueAction, MOST_ANSWER_BYTES, MOST_APP_JWT, MOST_CHANGED, MOST_EVENT_BYTES, MOST_FILE_PATH,
    MOST_GITLAB_NAMES, MOST_ITEMS, MOST_NAME, MOST_NUMBER, MOST_PAGE, MOST_PAGES, MOST_PATH,
    MOST_PUSHED, MOST_SAID, MOST_TOKEN_REPOSITORIES, OwnerKind, PullAction, QueueState,
    ReleaseAction, Severity, Visibility,
};

/// The names of `all`, in its order.
fn names<T: Copy>(all: &[T], name: fn(T) -> &'static str) -> Vec<&'static str> {
    all.iter().copied().map(name).collect()
}

#[test]
fn the_tables_are_the_constants() {
    let seconds = Duration::as_secs;
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "AGENT": AGENT,
            "ALERT_STATES": names(&AlertState::ALL, AlertState::name),
            "ALERT_TOOLS": names(&AlertTool::ALL, AlertTool::name),
            "APP_JWT_BACKDATED": seconds(&APP_JWT_BACKDATED),
            "APP_JWT_LASTS": seconds(&APP_JWT_LASTS),
            "CHECK_KINDS": names(&CheckKind::ALL, CheckKind::name),
            "CHECK_STATES": names(&CheckState::ALL, CheckState::name),
            "CODEBERG_API": CODEBERG_API,
            "DEPLOYMENT_STATES": names(&DeploymentState::ALL, DeploymentState::name),
            "ENTRY_KINDS": names(&EntryKind::ALL, EntryKind::name),
            "EVENT_KINDS": names(&EventKind::ALL, EventKind::name),
            "FORGEJO_PAGE": FORGEJO_PAGE,
            "GITHUB_API": GITHUB_API,
            "GITHUB_MEDIA": GITHUB_MEDIA,
            "GITHUB_PUSHED": GITHUB_PUSHED,
            "GITHUB_VERSION": GITHUB_VERSION,
            "GITLAB_API": GITLAB_API,
            "GRAPHQL_RATE_LIMITED": GRAPHQL_RATE_LIMITED,
            "GRAPHQL_RATE_LIMITED_AT": GRAPHQL_RATE_LIMITED_AT,
            "ISSUE_ACTIONS": names(&IssueAction::ALL, IssueAction::name),
            "MOST_ANSWER_BYTES": MOST_ANSWER_BYTES,
            "MOST_APP_JWT": seconds(&MOST_APP_JWT),
            "MOST_CHANGED": MOST_CHANGED,
            "MOST_EVENT_BYTES": MOST_EVENT_BYTES,
            "MOST_FILE_PATH": MOST_FILE_PATH,
            "MOST_GITLAB_NAMES": MOST_GITLAB_NAMES,
            "MOST_ITEMS": MOST_ITEMS,
            "MOST_NAME": MOST_NAME,
            "MOST_NUMBER": MOST_NUMBER,
            "MOST_PAGE": MOST_PAGE,
            "MOST_PAGES": MOST_PAGES,
            "MOST_PATH": MOST_PATH,
            "MOST_PUSHED": MOST_PUSHED,
            "MOST_SAID": MOST_SAID,
            "MOST_TOKEN_REPOSITORIES": MOST_TOKEN_REPOSITORIES,
            "OWNER_KINDS": names(&OwnerKind::ALL, OwnerKind::name),
            "PULL_ACTIONS": names(&PullAction::ALL, PullAction::name),
            "QUEUE_STATES": names(&QueueState::ALL, QueueState::name),
            "RELEASE_ACTIONS": names(&ReleaseAction::ALL, ReleaseAction::name),
            "SEVERITIES": names(&Severity::ALL, Severity::name),
            "VISIBILITIES": names(&Visibility::ALL, Visibility::name),
        }))
        .unwrap();
}
