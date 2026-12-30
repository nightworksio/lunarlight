//! The flows held to recorded conversations with each forge.
//!
//! Each file of `tests/cassettes/` is a cassette, in the format of
//! `schemas/cassette.schema.json`, of one conversation, replayed by
//! `lunarlight-cassette` through [`run`]. A flow's every request is held to
//! a recorded one, its method, its URL, the headers a forge reads with
//! their secrets standing for the named one, and its body, and is handed
//! that one's response; a replay ends with every exchange asked for.

#[cfg(test)]
mod replay {
    use std::time::Duration;

    use lunarlight_cassette::{Cassette, Matching, Replay};
    use lunarlight_forge::{
        Api, Commit, Error, Flow, Forge, Issue, Kind, Limits, NewPull, NewRelease, State, Token,
        Which,
    };
    use lunarlight_http::run;
    use lunarlight_secret::Secret;

    /// The headers a flow sends, each compared with the recorded one.
    const SENT: [&str; 6] = [
        "accept",
        "authorization",
        "content-type",
        "job-token",
        "user-agent",
        "x-github-api-version",
    ];

    /// A cassette, replayed.
    struct Conversation {
        name: String,
        replay: Replay,
    }

    impl Conversation {
        fn of(name: &str) -> Self {
            let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/cassettes");
            let files = lunarlight_testkit::vectors::files(directory).unwrap();
            let (_, bytes) = files.into_iter().find(|(file, _)| file == name).unwrap();
            let cassette = Cassette::from_json(
                std::str::from_utf8(&bytes).unwrap(),
                lunarlight_cassette::Limits::new(),
            )
            .unwrap();
            let matching = SENT
                .iter()
                .fold(Matching::default(), |matching, name| matching.header(name));
            Self {
                name: name.to_owned(),
                replay: Replay::new(cassette).matching(matching),
            }
        }

        /// What `flow` finds, played against the recording.
        fn run<F: Flow<Error = Error>>(&self, flow: F) -> Result<F::Output, Error> {
            lunarlight_testkit::answered(run(flow, &self.replay)).unwrap()
        }

        fn finish(self) {
            self.replay.finish().expect(&self.name);
        }

        /// The conversation, which lets a request the cassette holds no
        /// answer to be refused: for a test of what the flow makes of it.
        fn strays_answered(self) -> Self {
            Self {
                replay: self.replay.strays_answered(),
                ..self
            }
        }
    }

    fn token(name: &str, value: &str) -> Secret<String> {
        Secret::named(name, value.to_owned())
    }

    #[test]
    fn github_issues_are_read_page_by_page_without_its_pull_requests() {
        let replay = Conversation::of("github-issues-paged.cassette");
        let repository = Api::github()
            .token(Token::Access(token("GITHUB_TOKEN", "ghp_example")))
            .unwrap()
            .limits(Limits::default().page(2))
            .repository("acme/app")
            .unwrap();
        let listed = replay.run(repository.issues(Which::Open)).unwrap().unwrap();
        let numbers: Vec<u64> = listed.items().iter().map(Issue::number).collect();
        assert_eq!(numbers, [9, 5]);
        assert!(listed.whole());
        replay.finish();
    }

    #[test]
    fn github_s_rate_limit_is_told_from_a_refused_token_with_when_it_resets() {
        let replay = Conversation::of("github-rate-limited.cassette");
        let repository = Api::github()
            .token(Token::Access(token("GITHUB_TOKEN", "ghp_example")))
            .unwrap()
            .repository("acme/app")
            .unwrap();
        let error = replay
            .run(repository.commits(Some("main")).unwrap())
            .unwrap_err();
        assert_eq!(error.reason(), Kind::RateLimited);
        assert_eq!(error.retry_after(), Some(Duration::from_mins(15)));
        assert!(error.to_string().contains("API rate limit exceeded"));
        replay.finish();
    }

    #[test]
    fn a_ci_job_opens_a_draft_merge_request_on_a_self_managed_gitlab_and_comments() {
        let replay = Conversation::of("gitlab-merge-request-opened.cassette");
        let repository = Api::at(Forge::GitLab, "https://git.example/gitlab/api/v4/")
            .unwrap()
            .token(Token::Job(token("CI_JOB_TOKEN", "job-example")))
            .unwrap()
            .repository("group/app")
            .unwrap();
        let pull = NewPull::new("Translations", "translations", "main")
            .body("Updated by the job.")
            .draft();
        let opened = replay.run(repository.open_pull(&pull).unwrap()).unwrap();
        assert_eq!(opened.number(), 6);
        assert!(opened.draft());
        assert_eq!(opened.state(), State::Open);
        assert!(opened.author().unwrap().bot());
        assert_eq!(opened.created().to_string(), "2026-01-01T11:00:00Z");
        let note = replay
            .run(repository.comment_on_pull(6, "Ready for review.").unwrap())
            .unwrap();
        assert_eq!((note.id(), note.url()), (501, None));
        replay.finish();
    }

    #[test]
    fn gitlab_commits_follow_a_link_that_names_the_project_by_its_id() {
        let replay = Conversation::of("gitlab-commits-paged.cassette");
        let repository = Api::gitlab()
            .token(Token::Access(token("GITLAB_TOKEN", "glpat-example")))
            .unwrap()
            .limits(Limits::default().page(2))
            .repository("group/sub/app")
            .unwrap();
        let listed = replay
            .run(repository.commits(Some("release/1.x")).unwrap())
            .unwrap()
            .unwrap();
        let shas: Vec<&str> = listed.items().iter().map(Commit::sha).collect();
        assert_eq!(shas, ["cccc", "bbbb", "aaaa"]);
        assert_eq!(listed.items()[0].parents(), ["bbbb"]);
        replay.finish();
    }

    #[test]
    fn a_release_is_published_on_a_forgejo_and_read_back_by_its_tag() {
        let replay = Conversation::of("forgejo-release-published.cassette");
        let repository = Api::at(Forge::Forgejo, "https://git.example/api/v1")
            .unwrap()
            .token(Token::Access(token("FORGEJO_TOKEN", "forgejo-example")))
            .unwrap()
            .repository("acme/app")
            .unwrap();
        let release = NewRelease::new("v1.0.0")
            .target("main")
            .name("One")
            .body("Notes");
        let published = replay.run(repository.publish(&release).unwrap()).unwrap();
        assert_eq!(published.tag(), "v1.0.0");
        assert_eq!(published.prerelease(), Some(false));
        assert_eq!(
            published.published().map(|at| at.to_string()).as_deref(),
            Some("2026-01-01T00:00:00Z")
        );
        let read = replay.run(repository.release("v1.0.0").unwrap()).unwrap();
        assert_eq!(read, Some(published));
        assert_eq!(
            replay.run(repository.release("v2.0.0").unwrap()).unwrap(),
            None
        );
        replay.finish();
    }

    #[test]
    fn nothing_answered_is_said_as_the_client_says() {
        // The cassette holds no answer for this repository: the request
        // strays, and its refusal is the test.
        let replay = Conversation::of("github-rate-limited.cassette").strays_answered();
        let repository = Api::github().repository("acme/other").unwrap();
        let error = replay.run(repository.releases()).unwrap_err();
        assert!(matches!(error.reason(), Kind::Unanswered(_)));
        assert!(error.unanswered_by().is_some());
    }
}
