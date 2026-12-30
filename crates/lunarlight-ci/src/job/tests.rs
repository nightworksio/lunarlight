use super::*;

fn variables<'a>(pairs: &[(&'a str, &'a str)]) -> Variables<'a> {
    pairs.iter().copied().collect()
}

fn job(pairs: &[(&str, &str)]) -> Job {
    Job::read(&variables(pairs)).unwrap()
}

#[test]
fn each_variable_set_to_something_is_named_in_the_order_of_the_names() {
    let read = variables(&[("B", "2"), ("EMPTY", ""), ("A", "1")]);
    assert_eq!(read.each().collect::<Vec<_>>(), [("A", "1"), ("B", "2")]);
    assert_eq!(variables(&[]).each().count(), 0);
}

#[test]
fn a_variable_set_to_nothing_is_not_set() {
    let variables = variables(&[("A", ""), ("B", "x"), ("T", "true"), ("F", "True")]);
    assert_eq!(variables.get("A"), None);
    assert_eq!(variables.get("B"), Some("x"));
    assert_eq!(variables.get("C"), None);
    assert!(variables.says("T"));
    assert!(!variables.says("F"));
    assert!(!variables.says("B"));
}

#[test]
fn variables_lent_by_a_map_are_read_where_they_are() {
    let environment: std::collections::HashMap<String, String> =
        [("GITLAB_CI", "true"), ("CI_JOB_ID", "12"), ("EMPTY", "")]
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect();
    let lent: Variables<'_> = environment.iter().collect();
    let held = &environment["CI_JOB_ID"];
    assert_eq!(lent.get("CI_JOB_ID").map(str::as_ptr), Some(held.as_ptr()));
    assert_eq!(lent.get("EMPTY"), None);
    let given: Variables<'static> = environment.clone().into_iter().collect();
    let pairs: Variables<'_> = environment
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    assert_eq!(lent, given);
    assert_eq!(lent, pairs);
    assert_eq!(Job::read(&lent), Job::read(&given));
    assert_eq!(format!("{lent:?}"), format!("{given:?}"));
}

#[test]
fn no_value_of_a_variable_is_printed() {
    let variables = variables(&[("GITHUB_TOKEN", "ghs_hunter2"), ("CI", "true")]);
    let printed = format!("{variables:?}");
    assert!(printed.contains("GITHUB_TOKEN"), "{printed}");
    assert!(!printed.contains("hunter2"), "{printed}");
}

#[test]
fn a_run_is_in_ci_where_ci_or_tf_build_is_set() {
    assert!(variables(&[("CI", "true")]).in_ci());
    assert!(variables(&[("CI", "1")]).in_ci());
    assert!(variables(&[("TF_BUILD", "True")]).in_ci());
    assert!(!variables(&[("CI", "")]).in_ci());
    assert!(!Variables::default().in_ci());
}

#[test]
fn each_ci_is_told_by_its_own_variable() {
    for (pairs, ci) in [
        (&[("GITHUB_ACTIONS", "true")][..], Ci::GithubActions),
        (
            &[("GITHUB_ACTIONS", "true"), ("GITEA_ACTIONS", "true")],
            Ci::GiteaActions,
        ),
        (
            &[
                ("GITHUB_ACTIONS", "true"),
                ("GITEA_ACTIONS", "true"),
                ("FORGEJO_ACTIONS", "true"),
            ],
            Ci::ForgejoActions,
        ),
        (&[("GITLAB_CI", "true")], Ci::GitlabCi),
        (&[("BUILDKITE", "true")], Ci::Buildkite),
        (&[("CIRCLECI", "true")], Ci::Circleci),
        (&[("TF_BUILD", "True")], Ci::AzurePipelines),
        (&[("BITBUCKET_BUILD_NUMBER", "4")], Ci::BitbucketPipelines),
        (&[("BUILD_TAG", "jenkins-a-1")], Ci::Jenkins),
    ] {
        assert_eq!(Ci::detect(&variables(pairs)), Some(ci), "{pairs:?}");
    }
    for pairs in [
        &[("GITHUB_ACTIONS", "1")][..],
        &[("GITLAB_CI", "")],
        &[("CI", "true")],
        &[],
    ] {
        assert_eq!(Job::read(&variables(pairs)), None, "{pairs:?}");
    }
}

#[test]
fn every_ci_has_a_name_of_its_own() {
    let mut names: Vec<&str> = Ci::ALL.iter().map(|ci| ci.name()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), Ci::ALL.len());
    let github: Vec<Ci> = Ci::ALL
        .into_iter()
        .filter(|ci| ci.speaks_github())
        .collect();
    assert_eq!(
        github,
        [Ci::ForgejoActions, Ci::GiteaActions, Ci::GithubActions]
    );
}

#[test]
fn a_github_job_names_its_run_and_its_files() {
    let job = job(&[
        ("GITHUB_ACTIONS", "true"),
        ("GITHUB_REPOSITORY", "acme/app"),
        ("GITHUB_REF", "refs/heads/main"),
        ("GITHUB_SHA", "abc"),
        ("GITHUB_RUN_ID", "42"),
        ("GITHUB_WORKFLOW", "ci"),
        ("GITHUB_OUTPUT", "/o"),
        ("GITHUB_ENV", "/e"),
        ("GITHUB_STEP_SUMMARY", "/s"),
    ]);
    assert_eq!(job.repository(), Some("acme/app"));
    assert_eq!(job.branch(), Some("main"));
    assert_eq!(job.tag(), None);
    assert_eq!(job.commit(), Some("abc"));
    assert_eq!(
        job.url(),
        Some("https://github.com/acme/app/actions/runs/42")
    );
    assert_eq!(job.pipeline(), Some("ci"));
    assert_eq!(job.output_file(), Some("/o"));
    assert_eq!(job.environment_file(), Some("/e"));
    assert_eq!(job.summary_file(), Some("/s"));
    assert_eq!(job.pull_request(), None);
    assert_eq!(job.default_branch(), None);
}

#[test]
fn a_pull_request_on_github_is_read_from_its_merge_ref() {
    let read = |event: &str, reference: &str| {
        job(&[
            ("GITHUB_ACTIONS", "true"),
            ("GITHUB_EVENT_NAME", event),
            ("GITHUB_REF", reference),
            ("GITHUB_BASE_REF", "main"),
        ])
        .pull_request()
        .cloned()
    };
    let pull = read("pull_request", "refs/pull/7/merge").unwrap();
    assert_eq!(
        (pull.number(), pull.target(), pull.fork()),
        (7, Some("main"), None)
    );
    assert_eq!(read("pull_request_target", "refs/pull/7/merge"), None);
    assert_eq!(read("pull_request", "refs/heads/7"), None);
    assert_eq!(read("pull_request", "refs/pull/7"), None);
    assert_eq!(read("pull_request", "refs/pull/07/merge"), None);
    assert_eq!(read("pull_request", "refs/pull/0/merge"), None);
    assert_eq!(read("pull_request", "refs/pull/+7/merge"), None);
}

#[test]
fn a_number_is_read_up_to_the_largest_every_language_holds() {
    assert_eq!(
        pull(Some("9007199254740991"), None, None).map(|pull| pull.number()),
        Some(MOST_NUMBER)
    );
    assert_eq!(pull(Some("9007199254740992"), None, None), None);
    assert_eq!(pull(Some("99999999999999999999999"), None, None), None);
    assert_eq!(pull(Some(""), None, None), None);
    assert_eq!(
        pull(Some("1"), None, None).map(|pull| pull.number()),
        Some(1)
    );
}

#[test]
fn the_event_names_the_default_branch_and_the_fork() {
    let base = job(&[
        ("GITHUB_ACTIONS", "true"),
        ("GITHUB_EVENT_NAME", "pull_request"),
        ("GITHUB_REF", "refs/pull/7/merge"),
        ("GITHUB_BASE_REF", "dev"),
    ]);
    let event = r#"{"repository": {"default_branch": "trunk"},
        "pull_request": {"number": 7, "base": {"ref": "main", "repo": {"full_name": "acme/app"}},
                         "head": {"repo": {"full_name": "someone/app"}}}}"#;
    let read = base.clone().with_event(event);
    assert_eq!(read.default_branch(), Some("trunk"));
    let pull = read.pull_request().unwrap();
    assert_eq!(
        (pull.number(), pull.target(), pull.fork()),
        (7, Some("main"), Some(true))
    );
    assert_eq!(base.clone().with_event("not json"), base);
    assert_eq!(base.clone().with_event("{}"), base);
    // An event that names a member twice says nothing: another reader of it
    // may keep the other branch.
    let twice = r#"{"repository": {"default_branch": "trunk", "default_branch": "main"}}"#;
    assert_eq!(base.clone().with_event(twice), base);
    // Padded with spaces to the longest that is read, and one past it.
    let padded = |length: usize| format!("{event}{}", " ".repeat(length - event.len()));
    let longest = padded(MOST_EVENT_BYTES);
    assert_eq!(base.clone().with_event(&longest), read);
    assert_eq!(base.clone().with_event(&padded(MOST_EVENT_BYTES + 1)), base);
}

#[test]
fn a_pull_request_from_its_own_repository_is_no_fork() {
    let event = |head: &str, base: &str| {
        format!(
            r#"{{"pull_request": {{"number": 3, "base": {{"repo": {base}}}, "head": {head}}}}}"#
        )
    };
    let fork = |head: &str, base: &str| {
        job(&[("GITHUB_ACTIONS", "true")])
            .with_event(&event(head, base))
            .pull_request()
            .and_then(PullRequest::fork)
    };
    let own = r#"{"full_name": "acme/app"}"#;
    assert_eq!(fork(&format!(r#"{{"repo": {own}}}"#), own), Some(false));
    assert_eq!(fork(r#"{"repo": {"full_name": "x/app"}}"#, own), Some(true));
    assert_eq!(fork(r#"{"repo": null}"#, own), Some(true));
    assert_eq!(fork(r#"{"repo": {"full_name": 1}}"#, own), Some(true));
    assert_eq!(fork(&format!(r#"{{"repo": {own}}}"#), "{}"), Some(true));
    assert_eq!(fork("{}", own), None);
    assert_eq!(fork("null", own), None);
    assert_eq!(fork(r#"{"ref": "feature"}"#, own), None);
}

#[test]
fn an_event_that_names_no_head_repository_keeps_what_the_variables_said() {
    let event = r#"{"pull_request": {"number": 5, "base": {"ref": "main"}}}"#;
    let read = job(&[("GITHUB_ACTIONS", "true")]).with_event(event);
    assert_eq!(read.pull_request().and_then(PullRequest::fork), None);
    let mut said = job(&[("GITHUB_ACTIONS", "true")]);
    said.pull_request = pull(Some("5"), None, Some(false));
    let kept = said.with_event(event).pull_request().cloned().unwrap();
    assert_eq!(
        (kept.number(), kept.target(), kept.fork()),
        (5, Some("main"), Some(false))
    );
}

#[test]
fn an_event_whose_pull_request_has_no_number_keeps_the_one_the_ref_names() {
    let base = job(&[
        ("GITEA_ACTIONS", "true"),
        ("GITHUB_EVENT_NAME", "pull_request"),
        ("GITHUB_REF", "refs/pull/9/head"),
        ("GITHUB_BASE_REF", "dev"),
    ]);
    for number in ["0", "-1", "\"9\"", "9007199254740992", "null"] {
        let read = base
            .clone()
            .with_event(&format!(r#"{{"pull_request": {{"number": {number}}}}}"#));
        let pull = read.pull_request().unwrap();
        assert_eq!(
            (pull.number(), pull.target(), pull.fork()),
            (9, Some("dev"), None),
            "{number}"
        );
    }
    let none =
        job(&[("GITHUB_ACTIONS", "true")]).with_event(r#"{"pull_request": {"number": "x"}}"#);
    assert_eq!(none.pull_request(), None);
    let named = job(&[("GITHUB_ACTIONS", "true")])
        .with_event(r#"{"pull_request": {"number": 4}, "repository": {"default_branch": ""}}"#);
    assert_eq!(named.pull_request().map(PullRequest::number), Some(4));
    assert_eq!(named.pull_request().and_then(PullRequest::target), None);
    assert_eq!(named.default_branch(), None);
}

#[test]
fn a_ci_that_does_not_speak_github_is_handed_no_event() {
    let base = job(&[("GITLAB_CI", "true"), ("CI_DEFAULT_BRANCH", "main")]);
    let read = base
        .clone()
        .with_event(r#"{"repository": {"default_branch": "trunk"}}"#);
    assert_eq!(read, base);
}

#[test]
fn forgejo_and_gitea_link_no_run() {
    for marker in ["FORGEJO_ACTIONS", "GITEA_ACTIONS"] {
        let job = job(&[
            ("GITHUB_ACTIONS", "true"),
            (marker, "true"),
            ("GITHUB_REPOSITORY", "acme/app"),
            ("GITHUB_RUN_ID", "42"),
            ("GITHUB_SERVER_URL", "https://forge.example"),
        ]);
        assert_eq!(job.url(), None);
        assert_eq!(job.repository(), Some("acme/app"));
    }
    let github = job(&[
        ("GITHUB_ACTIONS", "true"),
        ("GITHUB_REPOSITORY", "acme/app"),
        ("GITHUB_RUN_ID", "42"),
        ("GITHUB_SERVER_URL", "https://ghe.example"),
    ]);
    assert_eq!(
        github.url(),
        Some("https://ghe.example/acme/app/actions/runs/42")
    );
    assert_eq!(
        job(&[("GITHUB_ACTIONS", "true"), ("GITHUB_RUN_ID", "1")]).url(),
        None
    );
}

#[test]
fn a_merge_request_on_gitlab_says_whether_it_is_from_a_fork() {
    let fork = |source: &str, target: &str| {
        job(&[
            ("GITLAB_CI", "true"),
            ("CI_MERGE_REQUEST_IID", "3"),
            ("CI_MERGE_REQUEST_SOURCE_PROJECT_ID", source),
            ("CI_MERGE_REQUEST_PROJECT_ID", target),
        ])
        .pull_request()
        .and_then(PullRequest::fork)
    };
    assert_eq!(fork("1", "1"), Some(false));
    assert_eq!(fork("2", "1"), Some(true));
    assert_eq!(fork("", "1"), None);
    let tagged = job(&[
        ("GITLAB_CI", "true"),
        ("CI_COMMIT_TAG", "v1"),
        ("CI_COMMIT_REF_NAME", "v1"),
    ]);
    assert_eq!(tagged.tag(), Some("v1"));
    assert_eq!(tagged.branch(), None);
    assert_eq!(job(&[("GITLAB_CI", "true")]).reference(), None);
    assert_eq!(job(&[("GITLAB_CI", "true")]).branch(), None);
    assert_eq!(job(&[("GITLAB_CI", "true")]).tag(), None);
}

#[test]
fn buildkite_says_false_for_no_pull_request() {
    let read = |number: &str| {
        job(&[("BUILDKITE", "true"), ("BUILDKITE_PULL_REQUEST", number)])
            .pull_request()
            .map(PullRequest::number)
    };
    assert_eq!(read("false"), None);
    assert_eq!(read(""), None);
    assert_eq!(read("12"), Some(12));
    let named = job(&[
        ("BUILDKITE", "true"),
        ("BUILDKITE_ORGANIZATION_SLUG", "acme"),
        ("BUILDKITE_PIPELINE_SLUG", "app"),
    ]);
    assert_eq!(named.repository(), Some("acme/app"));
    assert_eq!(
        job(&[("BUILDKITE", "true"), ("BUILDKITE_PIPELINE_SLUG", "app")]).repository(),
        None
    );
}

#[test]
fn circleci_names_a_pull_request_by_its_link() {
    let read = |url: &str| {
        job(&[("CIRCLECI", "true"), ("CIRCLE_PULL_REQUEST", url)])
            .pull_request()
            .map(PullRequest::number)
    };
    assert_eq!(read("https://github.com/acme/app/pull/12"), Some(12));
    assert_eq!(read("https://github.com/acme/app/pull/12/files"), None);
    assert_eq!(read("https://github.com/acme/app/issues/12"), None);
}

#[test]
fn azure_names_a_pull_request_only_for_one() {
    let base = [
        ("TF_BUILD", "True"),
        ("SYSTEM_PULLREQUEST_PULLREQUESTID", "900"),
        ("SYSTEM_PULLREQUEST_TARGETBRANCH", "refs/heads/main"),
        ("SYSTEM_PULLREQUEST_ISFORK", "False"),
    ];
    assert_eq!(job(&base).pull_request(), None);
    let mut asked = base.to_vec();
    asked.push(("BUILD_REASON", "PullRequest"));
    let pull = job(&asked).pull_request().cloned().unwrap();
    assert_eq!(
        (pull.number(), pull.target(), pull.fork()),
        (900, Some("main"), Some(false))
    );
    asked.push(("SYSTEM_PULLREQUEST_PULLREQUESTNUMBER", "12"));
    asked.push(("SYSTEM_PULLREQUEST_ISFORK", "TRUE"));
    let pull = job(&asked).pull_request().cloned().unwrap();
    assert_eq!((pull.number(), pull.fork()), (12, Some(true)));
    asked.push(("SYSTEM_PULLREQUEST_ISFORK", "maybe"));
    asked.push(("SYSTEM_PULLREQUEST_TARGETBRANCH", "develop"));
    let pull = job(&asked).pull_request().cloned().unwrap();
    assert_eq!((pull.target(), pull.fork()), (Some("develop"), None));
}

#[test]
fn azure_links_its_run_with_the_project_encoded() {
    let linked = job(&[
        ("TF_BUILD", "True"),
        ("SYSTEM_COLLECTIONURI", "https://dev.azure.com/acme/"),
        ("SYSTEM_TEAMPROJECT", "My App/é~"),
        ("BUILD_BUILDID", "5"),
    ]);
    assert_eq!(
        linked.url(),
        Some("https://dev.azure.com/acme/My%20App%2F%C3%A9~/_build/results?buildId=5")
    );
    assert_eq!(
        job(&[("TF_BUILD", "True"), ("BUILD_BUILDID", "5")]).url(),
        None
    );
}

#[test]
fn bitbucket_links_its_run_by_the_repository_and_number() {
    let linked = job(&[
        ("BITBUCKET_BUILD_NUMBER", "8"),
        ("BITBUCKET_REPO_FULL_NAME", "acme/app"),
    ]);
    assert_eq!(
        linked.url(),
        Some("https://bitbucket.org/acme/app/pipelines/results/8")
    );
    assert_eq!(job(&[("BITBUCKET_BUILD_NUMBER", "8")]).url(), None);
}

#[test]
fn jenkins_reads_its_repository_from_the_remote() {
    for (remote, repository) in [
        ("https://github.com/acme/app.git", "acme/app"),
        ("https://github.com/acme/app.git/", "acme/app"),
        ("https://github.com/acme/app/", "acme/app"),
        ("git@github.com:acme/app.git", "acme/app"),
        ("ssh://git@host:22/acme/app", "acme/app"),
        ("https://user:token@github.com/acme/app", "acme/app"),
        ("https://gitlab.example/group/sub/app.git", "group/sub/app"),
    ] {
        let job = job(&[("BUILD_TAG", "jenkins-a-1"), ("GIT_URL", remote)]);
        assert_eq!(job.repository(), Some(repository), "{remote}");
    }
    assert_eq!(job(&[("BUILD_TAG", "x")]).repository(), None);
}

#[test]
fn a_remote_that_names_no_repository_on_a_forge_names_none() {
    for remote in [
        "/srv/git/acme/app.git",
        "file:///srv/git/acme/app.git",
        "https://user:token@host/app",
        "acme/app",
        "acme/.git",
        "app",
        "/app",
        "a/b:c",
        "host:/app",
    ] {
        let job = job(&[("BUILD_TAG", "jenkins-a-1"), ("GIT_URL", remote)]);
        assert_eq!(job.repository(), None, "{remote}");
    }
}

#[test]
fn a_token_in_the_remote_reaches_no_part_of_the_job() {
    for remote in [
        "https://user:token@github.com/acme/app",
        "https://user:token@host/app",
        "https://token@host",
        "https://host/acme/app.git?private_token=token",
        "https://host/acme/app#token",
        "user:token@host:acme/app",
    ] {
        let job = job(&[("BUILD_TAG", "jenkins-a-1"), ("GIT_URL", remote)]);
        let printed = format!("{job:?}");
        assert!(!printed.contains("token"), "{printed}");
    }
}

#[test]
fn jenkins_builds_a_tag_else_the_branch_a_change_comes_from_else_its_branch() {
    let reference = |pairs: &[(&str, &str)]| {
        let mut all = vec![("BUILD_TAG", "x")];
        all.extend_from_slice(pairs);
        job(&all).reference().map(str::to_owned)
    };
    assert_eq!(
        reference(&[("TAG_NAME", "v1"), ("BRANCH_NAME", "PR-3")]).as_deref(),
        Some("refs/tags/v1")
    );
    assert_eq!(
        reference(&[("CHANGE_BRANCH", "feature"), ("BRANCH_NAME", "PR-3")]).as_deref(),
        Some("refs/heads/feature")
    );
    assert_eq!(
        reference(&[("BRANCH_NAME", "main")]).as_deref(),
        Some("refs/heads/main")
    );
    assert_eq!(reference(&[]), None);
    let fork = |pairs: &[(&str, &str)]| {
        let mut all = vec![("BUILD_TAG", "x"), ("CHANGE_ID", "3")];
        all.extend_from_slice(pairs);
        job(&all).pull_request().and_then(PullRequest::fork)
    };
    assert_eq!(fork(&[("CHANGE_FORK", "someone")]), Some(true));
    assert_eq!(fork(&[]), None);
}

#[test]
fn a_required_variable_is_its_value_or_an_error_that_names_it() {
    let variables = variables(&[("A", "x"), ("B", "")]);
    assert_eq!(variables.required("A"), Ok("x"));
    for name in ["B", "C"] {
        let unset = variables.required(name).unwrap_err();
        assert_eq!((unset.kind(), unset.name()), ("not_set", name));
        assert_eq!(unset.to_string(), format!("{name} is not set"));
    }
}

#[test]
fn a_job_is_read_as_the_ci_it_is_said_to_be_whatever_marks_it() {
    let marked = variables(&[("GITHUB_ACTIONS", "true"), ("GITHUB_RUN_ID", "9")]);
    let as_gitea = Job::of(Ci::GiteaActions, &marked);
    assert_eq!(
        (as_gitea.ci(), as_gitea.run_id()),
        (Ci::GiteaActions, Some("9"))
    );
    // A GitHub-style runner that does not say it is one.
    let unmarked = variables(&[("GITHUB_REPOSITORY", "acme/app"), ("GITHUB_RUN_ID", "9")]);
    assert_eq!(Job::read(&unmarked), None);
    let job = Job::of(Ci::GithubActions, &unmarked);
    assert_eq!(job.repository(), Some("acme/app"));
    assert_eq!(
        job.url(),
        Some("https://github.com/acme/app/actions/runs/9")
    );
    assert_eq!(
        Job::read(&marked),
        Some(Job::of(Ci::GithubActions, &marked))
    );
}

#[test]
fn a_github_style_run_names_its_api_workflow_run_and_event() {
    let job = job(&[
        ("GITHUB_ACTIONS", "true"),
        ("GITHUB_API_URL", "https://api.github.com"),
        (
            "GITHUB_WORKFLOW_REF",
            "acme/app/.github/workflows/build.yml@refs/pull/7/merge",
        ),
        ("GITHUB_RUN_ID", "1234"),
        ("GITHUB_RUN_ATTEMPT", "2"),
        ("GITHUB_EVENT_NAME", "pull_request"),
        (
            "GITHUB_EVENT_PATH",
            "/home/runner/work/_temp/_github_workflow/event.json",
        ),
    ]);
    assert_eq!(job.api_url(), Some("https://api.github.com"));
    let workflow = job.workflow().unwrap();
    assert_eq!(
        (workflow.repository(), workflow.path(), workflow.reference()),
        (
            "acme/app",
            ".github/workflows/build.yml",
            "refs/pull/7/merge"
        )
    );
    assert_eq!((job.run_id(), job.run_attempt()), (Some("1234"), Some(2)));
    assert_eq!(job.event_name(), Some("pull_request"));
    assert_eq!(
        job.event_file(),
        Some("/home/runner/work/_temp/_github_workflow/event.json")
    );
}

#[test]
fn a_workflow_ref_not_in_its_form_names_no_workflow() {
    for written in [
        "acme/app/.github/workflows/build.yml",
        "acme/app/.github/workflows/build.yml@main",
        "acme/app@refs/heads/main",
        "acme/app/@refs/heads/main",
        "/app/build.yml@refs/heads/main",
        "acme//build.yml@refs/heads/main",
        "acme/app/build.yml@refs/",
    ] {
        let job = job(&[("GITHUB_ACTIONS", "true"), ("GITHUB_WORKFLOW_REF", written)]);
        assert_eq!(job.workflow(), None, "{written}");
    }
    // The first `@refs/` ends the path, which may hold an `@` of its own.
    let job = job(&[
        ("FORGEJO_ACTIONS", "true"),
        ("GITHUB_WORKFLOW_REF", "acme/app/a@b.yml@refs/tags/v1@x"),
    ]);
    let workflow = job.workflow().unwrap();
    assert_eq!(
        (workflow.repository(), workflow.path(), workflow.reference()),
        ("acme/app", "a@b.yml", "refs/tags/v1@x")
    );
}

#[test]
fn each_ci_names_its_run_its_attempt_and_what_started_it() {
    for (pairs, run, attempt, event, api) in [
        (
            vec![
                ("GITLAB_CI", "true"),
                ("CI_PIPELINE_ID", "77"),
                ("CI_JOB_RETRY_COUNT", "0"),
                ("CI_PIPELINE_SOURCE", "merge_request_event"),
                ("CI_API_V4_URL", "https://gitlab.example/api/v4"),
            ],
            Some("77"),
            Some(1),
            Some("merge_request_event"),
            Some("https://gitlab.example/api/v4"),
        ),
        (
            vec![
                ("BUILDKITE", "true"),
                ("BUILDKITE_BUILD_ID", "0190-ab"),
                ("BUILDKITE_RETRY_COUNT", "2"),
                ("BUILDKITE_SOURCE", "webhook"),
            ],
            Some("0190-ab"),
            Some(3),
            Some("webhook"),
            None,
        ),
        (
            vec![("CIRCLECI", "true"), ("CIRCLE_WORKFLOW_ID", "w-1")],
            Some("w-1"),
            None,
            None,
            None,
        ),
        (
            vec![
                ("TF_BUILD", "True"),
                ("BUILD_BUILDID", "512"),
                ("SYSTEM_JOBATTEMPT", "1"),
                ("BUILD_REASON", "IndividualCI"),
            ],
            Some("512"),
            Some(1),
            Some("IndividualCI"),
            None,
        ),
        (
            vec![
                ("BITBUCKET_BUILD_NUMBER", "3"),
                ("BITBUCKET_PIPELINE_UUID", "{a-b}"),
                ("BITBUCKET_STEP_RUN_NUMBER", "4"),
            ],
            Some("{a-b}"),
            Some(4),
            None,
            None,
        ),
        (
            vec![("BUILD_TAG", "jenkins-app-8"), ("BUILD_NUMBER", "8")],
            Some("8"),
            None,
            None,
            None,
        ),
    ] {
        let job = job(&pairs);
        assert_eq!(
            (
                job.run_id(),
                job.run_attempt(),
                job.event_name(),
                job.api_url()
            ),
            (run, attempt, event, api),
            "{:?}",
            job.ci()
        );
        assert_eq!((job.workflow(), job.event_file()), (None, None));
        assert_eq!(job.job_id(), None, "{:?}", job.ci());
    }
}

#[test]
fn gitlab_names_each_job_by_an_id_of_its_own_beside_its_retries() {
    let first = job(&[
        ("GITLAB_CI", "true"),
        ("CI_PIPELINE_ID", "77"),
        ("CI_JOB_ID", "1201"),
    ]);
    assert_eq!(
        (first.run_id(), first.job_id(), first.run_attempt()),
        (Some("77"), Some("1201"), None)
    );
    let retried = job(&[
        ("GITLAB_CI", "true"),
        ("CI_PIPELINE_ID", "77"),
        ("CI_JOB_ID", "1207"),
        ("CI_JOB_RETRY_COUNT", "1"),
    ]);
    assert_eq!(
        (retried.run_id(), retried.job_id(), retried.run_attempt()),
        (Some("77"), Some("1207"), Some(2))
    );
    let unset = job(&[("GITLAB_CI", "true"), ("CI_JOB_ID", "")]);
    assert_eq!(unset.job_id(), None);
    let github = job(&[("GITHUB_ACTIONS", "true"), ("CI_JOB_ID", "1201")]);
    assert_eq!(github.job_id(), None);
}

#[test]
fn an_attempt_is_a_whole_number_from_one_every_language_holds() {
    let github = |written: &str| {
        job(&[("GITHUB_ACTIONS", "true"), ("GITHUB_RUN_ATTEMPT", written)]).run_attempt()
    };
    let gitlab = |written: &str| {
        job(&[("GITLAB_CI", "true"), ("CI_JOB_RETRY_COUNT", written)]).run_attempt()
    };
    assert_eq!(github("1"), Some(1));
    assert_eq!(github("9007199254740991"), Some(9_007_199_254_740_991));
    for refused in ["0", "01", "+1", "-1", "1.0", " 1", "9007199254740992", "x"] {
        assert_eq!(github(refused), None, "{refused}");
    }
    assert_eq!(gitlab("0"), Some(1));
    assert_eq!(gitlab("9007199254740990"), Some(9_007_199_254_740_991));
    for refused in ["00", "01", "-1", "9007199254740991", "18446744073709551615"] {
        assert_eq!(gitlab(refused), None, "{refused}");
    }
}
