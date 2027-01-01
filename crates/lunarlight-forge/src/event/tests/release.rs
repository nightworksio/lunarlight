//! A release event's action, as each forge names it.

use super::*;

fn release_of(event: Event) -> ReleaseEvent {
    match event {
        Event::Release(release) => release,
        other => panic!("not a release: {other:?}"),
    }
}

#[test]
fn a_release_event_s_action_is_read_as_each_forge_names_it() {
    let hub = |forge: Forge, action: &str| {
        let body = json!({
            "action": action,
            "release": {
                "tag_name": "v1", "name": "One", "body": "notes", "draft": false,
                "prerelease": true, "html_url": "https://x.example/r/v1",
                "created_at": "2026-01-01T00:00:00Z", "published_at": null,
            },
            "repository": { "full_name": "acme/app" },
        });
        release_of(read(forge, "release", &body))
    };
    let cases = [
        (Forge::GitHub, "published", ReleaseAction::Published),
        (Forge::GitHub, "edited", ReleaseAction::Edited),
        (Forge::GitHub, "updated", ReleaseAction::Other),
        (Forge::GitHub, "deleted", ReleaseAction::Deleted),
        (Forge::GitHub, "released", ReleaseAction::Other),
        (Forge::Forgejo, "published", ReleaseAction::Published),
        (Forge::Forgejo, "updated", ReleaseAction::Edited),
        (Forge::Forgejo, "edited", ReleaseAction::Other),
        (Forge::Forgejo, "deleted", ReleaseAction::Deleted),
    ];
    for (forge, said, action) in cases {
        let event = hub(forge, said);
        assert_eq!((event.action(), event.said()), (action, said), "{forge:?}");
        assert_eq!(event.repository(), "acme/app");
        assert_eq!(event.release().tag(), "v1");
        assert_eq!(event.release().prerelease(), Some(true));
    }
    let lab = |action: &str| {
        let body = json!({
            "action": action, "tag": "v2", "name": null, "description": "d",
            "url": "https://gitlab.example/g/a/-/releases/v2",
            "created_at": "2026-10-28 21:42:40 UTC", "released_at": "2026-10-29T00:00:00Z",
            "project": { "path_with_namespace": "g/a" },
        });
        release_of(read(Forge::GitLab, "Release Hook", &body))
    };
    for (said, action) in [
        ("create", ReleaseAction::Published),
        ("update", ReleaseAction::Edited),
        ("delete", ReleaseAction::Deleted),
        ("published", ReleaseAction::Other),
    ] {
        let event = lab(said);
        assert_eq!(event.action(), action);
        let release = event.release();
        assert_eq!(
            (release.tag(), release.name(), release.body()),
            ("v2", None, Some("d"))
        );
        assert_eq!(
            (release.draft(), release.prerelease(), release.upcoming()),
            (false, None, None)
        );
        assert_eq!(
            release.created().unwrap().to_string(),
            "2026-10-28T21:42:40Z"
        );
        assert_eq!(
            release.published().unwrap().to_string(),
            "2026-10-29T00:00:00Z"
        );
    }
    let names: Vec<&str> = ReleaseAction::ALL
        .iter()
        .map(|action| action.name())
        .collect();
    assert_eq!(names, ["published", "edited", "deleted", "other"]);
}
