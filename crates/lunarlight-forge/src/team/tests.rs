use lunarlight_testkit::exchange::{driven, response};

use super::*;
use crate::api::{Api, Limits};
use crate::testing::{asked, first};

#[test]
fn an_organization_s_teams_are_listed_and_a_gitlab_group_s_from_itself() {
    let (urls, found) = asked(
        Api::github().organization("acme").unwrap().teams().unwrap(),
        &[(
            200,
            r#"[{"id": 1, "name": "Core Team", "slug": "core-team"}]"#,
        )],
    );
    assert_eq!(
        urls,
        ["GET https://api.github.com/orgs/acme/teams?per_page=100"]
    );
    let found = found.unwrap().unwrap();
    assert_eq!(found.items()[0].slug(), "core-team");
    assert_eq!(
        (found.items()[0].id(), found.items()[0].name()),
        (Some(1), "Core Team")
    );
    let (_, found) = asked(
        Api::codeberg()
            .organization("acme")
            .unwrap()
            .teams()
            .unwrap(),
        &[(200, r#"[{"id": 3, "name": "Owners"}]"#), (200, "[]")],
    );
    assert_eq!(found.unwrap().unwrap().items()[0].slug(), "Owners");
    let (urls, found) = asked(
        Api::gitlab().organization("g").unwrap().teams().unwrap(),
        &[
            (
                200,
                r#"{"id": 1, "name": "G", "path": "g", "full_path": "g"}"#,
            ),
            (200, r#"[{"id": 2, "name": "Sub", "full_path": "g/sub"}]"#),
        ],
    );
    assert_eq!(
        urls,
        [
            "GET https://gitlab.com/api/v4/groups/g",
            "GET https://gitlab.com/api/v4/groups/g/descendant_groups?per_page=100",
        ]
    );
    let found = found.unwrap().unwrap();
    let slugs: Vec<&str> = found.items().iter().map(Team::slug).collect();
    assert_eq!(slugs, ["g", "g/sub"]);
    assert!(found.whole());
    for api in [Api::github(), Api::gitlab(), Api::codeberg()] {
        let user = api.user("u").unwrap().teams().unwrap_err();
        assert_eq!(user.reason(), Kind::Unsupported);
    }
}

#[test]
fn a_gitlab_group_not_there_has_no_teams() {
    let teams = || Api::gitlab().organization("g").unwrap().teams().unwrap();
    let (urls, found) = asked(teams(), &[(404, "{}")]);
    assert_eq!((urls.len(), found.unwrap()), (1, None));
    let (_, found) = asked(
        teams(),
        &[
            (200, r#"{"id": 1, "name": "G", "full_path": "g"}"#),
            (404, "{}"),
        ],
    );
    assert_eq!(found.unwrap(), None);
    let (_, refused) = asked(teams(), &[(200, r#"{"id": 1, "name": "G"}"#)]);
    assert_eq!(refused.unwrap_err().reason(), Kind::Malformed);
    let (_, refused) = asked(teams(), &[(403, "{}")]);
    assert_eq!(refused.unwrap_err().reason(), Kind::Forbidden);
    let mut flow = teams();
    let mut answers = [
        response(200, &[], r#"{"id": 1, "name": "G", "full_path": "g"}"#),
        response(200, &[], "[]"),
    ]
    .into_iter();
    let ran = driven(&mut flow, &mut answers);
    assert_eq!(ran.came.unwrap().unwrap().unwrap().items().len(), 1);
    assert!(flow.start().url.expose().ends_with("/groups/g"));
}

#[test]
fn a_gitlab_group_counts_among_the_most_teams_read() {
    let limited = Api::gitlab().limits(Limits::default().items(1));
    let (_, found) = asked(
        limited.organization("g").unwrap().teams().unwrap(),
        &[
            (200, r#"{"id": 1, "name": "G", "full_path": "g"}"#),
            (200, r#"[{"id": 2, "name": "Sub", "full_path": "g/sub"}]"#),
        ],
    );
    let found = found.unwrap().unwrap();
    assert_eq!((found.items().len(), found.whole()), (1, false));
    let (_, refused) = asked(
        Api::github().organization("a").unwrap().teams().unwrap(),
        &[(200, r#"[{"id": 1, "name": "No slug"}]"#)],
    );
    assert_eq!(refused.unwrap_err().reason(), Kind::Malformed);
}

#[test]
fn a_team_s_members_are_listed_as_its_forge_names_it() {
    let team = Team::new;
    let url = |list: List<Account>| first(list).url.expose().to_string();
    let github = Api::github().organization("acme").unwrap();
    assert_eq!(
        url(github
            .team_members(&team(Some(1), "Core", "core team"), Membership::Direct)
            .unwrap()),
        "https://api.github.com/orgs/acme/teams/core%20team/members?per_page=100"
    );
    let forgejo = Api::codeberg().organization("acme").unwrap();
    assert_eq!(
        url(forgejo
            .team_members(&team(Some(3), "Owners", "Owners"), Membership::Inherited)
            .unwrap()),
        "https://codeberg.org/api/v1/teams/3/members?limit=50"
    );
    let unnumbered = forgejo.team_members(&team(None, "O", "O"), Membership::Direct);
    assert_eq!(unnumbered.unwrap_err().reason(), Kind::BadName);
    let gitlab = Api::gitlab().organization("g").unwrap();
    assert_eq!(
        url(gitlab
            .team_members(&team(Some(2), "Sub", "g/sub"), Membership::Direct)
            .unwrap()),
        "https://gitlab.com/api/v4/groups/2/members?per_page=100"
    );
    assert_eq!(
        url(gitlab
            .team_members(&team(None, "Sub", "g/sub"), Membership::Inherited)
            .unwrap()),
        "https://gitlab.com/api/v4/groups/g%2Fsub/members/all?per_page=100"
    );
    let user = Api::github().user("u").unwrap();
    let refused = user.team_members(&team(Some(1), "a", "a"), Membership::Direct);
    assert_eq!(refused.unwrap_err().reason(), Kind::Unsupported);
    let (read, listed) = members(Forge::GitLab, br#"[{"id": 1, "username": "a_bot_1"}]"#).unwrap();
    assert_eq!(
        (listed, read[0].login(), read[0].bot()),
        (1, "a_bot_1", true)
    );
    let (read, _) = members(Forge::GitHub, br#"[{"login": "octocat", "type": "User"}]"#).unwrap();
    assert_eq!(read[0].login(), "octocat");
    let names: Vec<&str> = Membership::ALL.iter().map(|one| one.name()).collect();
    assert_eq!(names, ["direct", "inherited"]);
}
