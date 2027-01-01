//! The bounds, the addresses and the names the twins in other languages
//! hold themselves to, written into `tables.json` for their tests to read:
//! each time in whole seconds, as the twins count one, and each closed set
//! of names in the order its variants are declared.

use std::time::Duration;

use lunarlight_testkit::tables::Tables;
use serde_json::{Value, json};

use crate::{
    AGENT, APP_JWT_BACKDATED, APP_JWT_LASTS, AccessLevel, AlertAction, AlertState, AlertTool,
    AllowedActions, AnnotationLevel, CODEBERG_API, CODEBERG_HOST, CheckKind, CheckState,
    CommentAction, CommentOn, CompareStatus, Conclusion, DeploymentState, EntryKind, EventKind,
    FORGEJO_IDENTITY_SCOPES, FORGEJO_PAGE, FileStatus, GHE_COM, GITHUB_API, GITHUB_HOST,
    GITHUB_IDENTITY_SCOPES, GITHUB_MEDIA, GITHUB_MOST_FILES, GITHUB_MOST_PULL_COMMITS,
    GITHUB_MOST_STATUS_BRANCHES, GITHUB_PUSHED, GITHUB_VARIABLES_PAGE, GITHUB_VERSION,
    GITLAB_ACCESS_LEVELS, GITLAB_API, GITLAB_HOST, GITLAB_IDENTITY_SCOPES, GITLAB_MOST_STATUS_TEXT,
    GRAPHQL_MOST_FIRST, GRAPHQL_MOST_NODES, GRAPHQL_RATE_LIMIT_FIELD, GRAPHQL_RATE_LIMITED,
    GRAPHQL_RATE_LIMITED_AT, HookEvent, IssueAction, MOST_ANNOTATION_DETAILS,
    MOST_ANNOTATION_MESSAGE, MOST_ANNOTATION_TITLE, MOST_ANNOTATIONS, MOST_ANSWER_BYTES,
    MOST_APP_JWT, MOST_CHANGED, MOST_CHECK_SUMMARY, MOST_CHECK_TEXT, MOST_DISPLAY_NAME, MOST_EMAIL,
    MOST_EMAILS, MOST_EVENT_BYTES, MOST_FILE_PATH, MOST_GITLAB_NAMES, MOST_INLINE_TEXT, MOST_ITEMS,
    MOST_LOGIN, MOST_NAME, MOST_NUMBER, MOST_PAGE, MOST_PAGES, MOST_PATH, MOST_PUSHED, MOST_SAID,
    MOST_TEXTS, MOST_TOKEN_REPOSITORIES, MOST_TREE_ENTRIES, MOST_TREE_TEXT, Membership,
    MergeMethod, NamespaceKind, OwnerKind, PullAction, QueueState, RENEWED_BEFORE, ReleaseAction,
    RepositoryOrder, ReviewAction, ReviewState, Severity, SquashOption, StatusState, Update,
    Visibility,
};

/// The closed sets a webhook delivery's events are read into.
fn events() -> Value {
    json!({
        "ALERT_ACTIONS": names(&AlertAction::ALL, AlertAction::name),
        "COMMENT_ACTIONS": names(&CommentAction::ALL, CommentAction::name),
        "COMMENT_ONS": names(&CommentOn::ALL, CommentOn::name),
        "EVENT_KINDS": names(&EventKind::ALL, EventKind::name),
        "ISSUE_ACTIONS": names(&IssueAction::ALL, IssueAction::name),
        "PULL_ACTIONS": names(&PullAction::ALL, PullAction::name),
        "RELEASE_ACTIONS": names(&ReleaseAction::ALL, ReleaseAction::name),
        "REVIEW_ACTIONS": names(&ReviewAction::ALL, ReviewAction::name),
    })
}

/// What an account is read within, and the scopes its token needs.
fn identity() -> Value {
    json!({
        "FORGEJO_IDENTITY_SCOPES": FORGEJO_IDENTITY_SCOPES,
        "GITHUB_IDENTITY_SCOPES": GITHUB_IDENTITY_SCOPES,
        "GITLAB_IDENTITY_SCOPES": GITLAB_IDENTITY_SCOPES,
        "MOST_DISPLAY_NAME": MOST_DISPLAY_NAME,
        "MOST_EMAIL": MOST_EMAIL,
        "MOST_EMAILS": MOST_EMAILS,
        "MOST_LOGIN": MOST_LOGIN,
    })
}

/// What a check is written within, and the names it is written by, apart
/// for the same reason as the rest.
fn report() -> Value {
    json!({
        "ANNOTATION_LEVELS": names(&AnnotationLevel::ALL, AnnotationLevel::name),
        "CONCLUSIONS": names(&Conclusion::ALL, Conclusion::name),
        "GITLAB_MOST_STATUS_TEXT": GITLAB_MOST_STATUS_TEXT,
        "MOST_ANNOTATIONS": MOST_ANNOTATIONS,
        "MOST_ANNOTATION_DETAILS": MOST_ANNOTATION_DETAILS,
        "MOST_ANNOTATION_MESSAGE": MOST_ANNOTATION_MESSAGE,
        "MOST_ANNOTATION_TITLE": MOST_ANNOTATION_TITLE,
        "MOST_CHECK_SUMMARY": MOST_CHECK_SUMMARY,
        "MOST_CHECK_TEXT": MOST_CHECK_TEXT,
        "STATUS_STATES": names(&StatusState::ALL, StatusState::name),
    })
}

/// What files are read and written within, and how long before a token
/// ends a new one is asked for, in whole seconds.
fn files() -> Value {
    json!({
        "MOST_INLINE_TEXT": MOST_INLINE_TEXT,
        "MOST_TEXTS": MOST_TEXTS,
        "MOST_TREE_ENTRIES": MOST_TREE_ENTRIES,
        "MOST_TREE_TEXT": MOST_TREE_TEXT,
        "RENEWED_BEFORE": RENEWED_BEFORE.as_secs(),
    })
}

/// The names of `all`, in its order.
fn names<T: Copy>(all: &[T], name: fn(T) -> &'static str) -> Vec<&'static str> {
    all.iter().copied().map(name).collect()
}

#[test]
fn the_tables_are_the_constants() {
    let seconds = Duration::as_secs;
    let mut table = json!({
        "AGENT": AGENT,
        "APP_JWT_BACKDATED": seconds(&APP_JWT_BACKDATED),
        "APP_JWT_LASTS": seconds(&APP_JWT_LASTS),
        "CODEBERG_API": CODEBERG_API,
        "CODEBERG_HOST": CODEBERG_HOST,
        "FORGEJO_PAGE": FORGEJO_PAGE,
        "GHE_COM": GHE_COM,
        "GITHUB_API": GITHUB_API,
        "GITHUB_HOST": GITHUB_HOST,
        "GITHUB_MEDIA": GITHUB_MEDIA,
        "GITHUB_MOST_FILES": GITHUB_MOST_FILES,
        "GITHUB_MOST_PULL_COMMITS": GITHUB_MOST_PULL_COMMITS,
        "GITHUB_MOST_STATUS_BRANCHES": GITHUB_MOST_STATUS_BRANCHES,
        "GITHUB_PUSHED": GITHUB_PUSHED,
        "GITHUB_VARIABLES_PAGE": GITHUB_VARIABLES_PAGE,
        "GITHUB_VERSION": GITHUB_VERSION,
        "GITLAB_ACCESS_LEVELS": GITLAB_ACCESS_LEVELS
            .map(|(level, value)| json!([level.name(), value])),
        "GITLAB_API": GITLAB_API,
        "GITLAB_HOST": GITLAB_HOST,
        "GRAPHQL_MOST_FIRST": GRAPHQL_MOST_FIRST,
        "GRAPHQL_MOST_NODES": GRAPHQL_MOST_NODES,
        "GRAPHQL_RATE_LIMITED": GRAPHQL_RATE_LIMITED,
        "GRAPHQL_RATE_LIMITED_AT": GRAPHQL_RATE_LIMITED_AT,
        "GRAPHQL_RATE_LIMIT_FIELD": GRAPHQL_RATE_LIMIT_FIELD,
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
    });
    // The closed sets apart, as one object of them all is past what the
    // macro expands.
    let sets = json!({
        "ACCESS_LEVELS": names(&AccessLevel::ALL, AccessLevel::name),
        "ALERT_STATES": names(&AlertState::ALL, AlertState::name),
        "ALERT_TOOLS": names(&AlertTool::ALL, AlertTool::name),
        "ALLOWED_ACTIONS": names(&AllowedActions::ALL, AllowedActions::name),
        "CHECK_KINDS": names(&CheckKind::ALL, CheckKind::name),
        "CHECK_STATES": names(&CheckState::ALL, CheckState::name),
        "COMPARE_STATUSES": names(&CompareStatus::ALL, CompareStatus::name),
        "DEPLOYMENT_STATES": names(&DeploymentState::ALL, DeploymentState::name),
        "ENTRY_KINDS": names(&EntryKind::ALL, EntryKind::name),
        "FILE_STATUSES": names(&FileStatus::ALL, FileStatus::name),
        "HOOK_EVENTS": names(&HookEvent::ALL, HookEvent::name),
        "MEMBERSHIPS": names(&Membership::ALL, Membership::name),
        "MERGE_METHODS": names(&MergeMethod::ALL, MergeMethod::name),
        "NAMESPACE_KINDS": names(&NamespaceKind::ALL, NamespaceKind::name),
        "OWNER_KINDS": names(&OwnerKind::ALL, OwnerKind::name),
        "QUEUE_STATES": names(&QueueState::ALL, QueueState::name),
        "REPOSITORY_ORDERS": names(&RepositoryOrder::ALL, RepositoryOrder::name),
        "REVIEW_STATES": names(&ReviewState::ALL, ReviewState::name),
        "SEVERITIES": names(&Severity::ALL, Severity::name),
        "SQUASH_OPTIONS": names(&SquashOption::ALL, SquashOption::name),
        "UPDATES": names(&Update::ALL, Update::name),
        "VISIBILITIES": names(&Visibility::ALL, Visibility::name),
    });
    if let (
        Some(table),
        Value::Object(sets),
        Value::Object(events),
        Value::Object(identity),
        Value::Object(files),
        Value::Object(report),
    ) = (
        table.as_object_mut(),
        sets,
        events(),
        identity(),
        files(),
        report(),
    ) {
        table.extend(sets);
        table.extend(events);
        table.extend(identity);
        table.extend(files);
        table.extend(report);
    }
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&table)
        .unwrap();
}
