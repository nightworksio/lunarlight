use super::*;

const COMMIT: &str = "8e5e7e5ab8b370d6c329ec480221332ada57f0ab";

fn action(text: &str) -> Action {
    match Uses::read(text) {
        Ok(Uses::Action(action)) => action,
        other => panic!("{text} is no action: {other:?}"),
    }
}

fn refused(text: &str) -> UsesKind {
    Uses::read(text).unwrap_err().reason()
}

#[test]
fn an_action_is_its_owner_its_repository_its_path_and_its_ref() {
    let checkout = action("actions/checkout@v4");
    assert_eq!(checkout.owner(), "actions");
    assert_eq!(checkout.repository(), "checkout");
    assert_eq!(checkout.path(), None);
    assert_eq!(checkout.reference(), "v4");
    let nested = action("github/codeql-action/upload/sarif@main");
    assert_eq!(nested.path(), Some("upload/sarif"));
    let workflow = action("acme/ci/.github/workflows/build.yml@refs/heads/main");
    assert_eq!(workflow.path(), Some(".github/workflows/build.yml"));
    assert_eq!(workflow.reference(), "refs/heads/main");
}

#[test]
fn an_action_named_by_its_whole_url_keeps_its_host() {
    let forgejo = action("https://code.forgejo.org/actions/checkout@v4");
    assert_eq!(forgejo.origin(), Some("https://code.forgejo.org"));
    assert_eq!(forgejo.host(), Some("code.forgejo.org"));
    assert_eq!(
        (forgejo.owner(), forgejo.repository(), forgejo.path()),
        ("actions", "checkout", None)
    );
    assert_eq!(forgejo.reference(), "v4");
    let plain = action("http://git.example:3000/acme/ci/.forgejo/workflows/build.yml@main");
    assert_eq!(plain.origin(), Some("http://git.example:3000"));
    assert_eq!(plain.host(), Some("git.example:3000"));
    assert_eq!(plain.path(), Some(".forgejo/workflows/build.yml"));
    assert_eq!(action("actions/checkout@v4").host(), None);
    assert_eq!(action("actions/checkout@v4").origin(), None);
    let pinned = Uses::read(&format!(
        "https://code.forgejo.org/actions/checkout@{COMMIT}"
    ));
    assert!(pinned.unwrap().pinned());
}

#[test]
fn an_action_is_pinned_only_to_a_full_commit_in_lower_case() {
    // A commit of a repository of SHA-256 is sixty-four digits.
    let longer = format!("{COMMIT}{}", &COMMIT[..24]);
    for reference in [COMMIT, longer.as_str()] {
        let uses = Uses::read(&format!("actions/checkout@{reference}")).unwrap();
        assert!(uses.pinned(), "{reference}");
    }
    for reference in [
        "v4",
        "8e5e7e5",
        &COMMIT[1..],
        &format!("{COMMIT}0"),
        &longer[1..],
        &format!("{longer}0"),
        &COMMIT.to_ascii_uppercase(),
        &format!("{}g", &COMMIT[1..]),
    ] {
        let uses = Uses::read(&format!("actions/checkout@{reference}")).unwrap();
        assert!(!uses.pinned(), "{reference}");
    }
}

#[test]
fn a_local_action_is_pinned_to_the_workflow_s_own_commit() {
    let uses = Uses::read("./.github/actions/setup").unwrap();
    assert_eq!(uses.form(), "local");
    assert!(uses.pinned());
    let Uses::Local(local) = Uses::read("./").unwrap() else {
        panic!("the root is an action of its own");
    };
    assert_eq!(local.path(), "./");
}

#[test]
fn an_image_is_pinned_by_its_digest_alone() {
    let digest = format!("sha256:{}", "a".repeat(64));
    let pinned = Uses::read(&format!("docker://alpine@{digest}")).unwrap();
    assert_eq!(pinned.form(), "docker");
    assert!(pinned.pinned());
    let Uses::Docker(docker) = pinned else {
        panic!("an image");
    };
    assert_eq!(docker.digest(), Some(digest.as_str()));
    assert_eq!(docker.image(), format!("alpine@{digest}"));
    for image in [
        "alpine:3.20",
        "alpine",
        "ghcr.io/acme/tool:1@sha256:abc",
        &format!("alpine@sha512:{}", "a".repeat(64)),
        &format!("alpine@sha256:{}", "A".repeat(64)),
    ] {
        let uses = Uses::read(&format!("docker://{image}")).unwrap();
        assert!(!uses.pinned(), "{image}");
    }
}

#[test]
fn what_names_nothing_a_runner_runs_is_refused_by_its_kind() {
    assert_eq!(refused(""), UsesKind::Empty);
    assert_eq!(refused("${{ matrix.action }}"), UsesKind::Expression);
    assert_eq!(
        refused("actions/checkout@${{ env.REF }}"),
        UsesKind::Expression
    );
    assert_eq!(refused("actions/checkout"), UsesKind::NoReference);
    assert_eq!(refused("actions/checkout@"), UsesKind::NoReference);
    assert_eq!(
        refused("https://code.forgejo.org/actions/checkout"),
        UsesKind::NoReference
    );
    for malformed in [
        "actions@v4",
        "/checkout@v4",
        "actions/@v4",
        "actions//checkout@v4",
        "actions/checkout/@v4",
        "actions/checkout@v4@v5",
        "actions\\checkout@v4",
        "actions/checkout @v4",
        "actions/checkout@v4\n",
        "docker://",
        "https://code.forgejo.org",
        "https:///actions/checkout@v4",
        "https://user@code.forgejo.org/actions/checkout@v4",
        "https://code\\forgejo.org/actions/checkout@v4",
        "https://code.forgejo.org/actions@v4",
        "ftp://code.forgejo.org/actions/checkout@v4",
    ] {
        assert_eq!(refused(malformed), UsesKind::Malformed, "{malformed:?}");
    }
}

#[test]
fn every_kind_has_its_name_and_its_sentence() {
    for (kind, name) in [
        (UsesKind::Empty, "empty"),
        (UsesKind::Expression, "expression"),
        (UsesKind::NoReference, "no_reference"),
        (UsesKind::Malformed, "malformed"),
    ] {
        let error = UsesError { kind };
        assert_eq!((error.reason(), error.kind()), (kind, name));
        assert!(error.to_string().starts_with("uses "));
    }
    assert_eq!(Uses::read("a/b@c").unwrap().form(), "action");
}
