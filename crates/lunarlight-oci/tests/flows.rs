//! The flows held to recorded conversations with registries.
//!
//! Each file of `tests/cassettes/` is a cassette, in the format of
//! `schemas/cassette.schema.json`, of one conversation, replayed by
//! `lunarlight-cassette`. A flow's every request is held to a recorded one,
//! its method, its URL, the headers a registry reads with their secrets
//! standing for any, and its body, and is handed that one's response. The
//! exchanges are asked for in the order they were recorded, as a registry
//! sees them, and a replay ends with every exchange asked for. A redirect to
//! an origin the registry lists is followed through the file, as a client
//! that follows redirects to those alone would, and sends no credential
//! along; any other redirect is the answer. A conversation replayed for a
//! client that follows none hands every redirect back, for the flow to
//! follow.

#[cfg(test)]
mod replay {
    use lunarlight_cassette::{Cassette, Matching, Replay};
    use lunarlight_http::{Http as _, Request, Response};
    use lunarlight_oci::{
        Artifact, Credentials, Descriptor, Digest, Error, Flow, Form, Kind, Limits, Manifest,
        Platform, Pushed, Reference, Registry, Session, Step, TOKEN_LASTS, TOKEN_MARGIN, media,
    };
    use lunarlight_secret::Secret;
    use lunarlight_testkit::FakeClock;

    /// The headers a flow sends, each compared with the recorded one. A flow
    /// that sends another fails, so none goes unseen.
    const SENT: [&str; 3] = ["accept", "authorization", "content-type"];

    /// A cassette, replayed as a client that follows some redirects would ask for it.
    struct Conversation {
        name: String,
        replay: Replay,
        redirects: Vec<String>,
    }

    impl Conversation {
        /// The same conversation, of a client that follows no redirect.
        fn unfollowed(self) -> Self {
            Self {
                redirects: Vec::new(),
                ..self
            }
        }
    }

    impl Conversation {
        fn of(name: &str, registry: &Registry) -> Self {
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
                replay: Replay::new(cassette).matching(matching).in_order(),
                redirects: registry.redirects().to_vec(),
            }
        }

        /// The recorded response to `request`, which is held to the recording.
        fn answer(&self, request: Request) -> Response {
            for (header, _) in &request.headers {
                assert!(
                    SENT.iter().any(|sent| header.eq_ignore_ascii_case(sent)),
                    "{}: {header} is sent and compared with nothing",
                    self.name
                );
            }
            let shown = request.to_string();
            lunarlight_testkit::answered(self.replay.send(request))
                .unwrap()
                .unwrap_or_else(|error| panic!("{}: {shown}: {error}", self.name))
        }

        /// The answer to `request` from a client that follows a redirect to the
        /// registry's own redirects, and sends no credential there.
        fn following(&self, request: Request) -> Response {
            let method = request.method;
            let mut response = self.answer(request);
            while matches!(response.status, 301 | 302 | 303 | 307 | 308) {
                let location = response
                    .headers
                    .get("location")
                    .unwrap()
                    .expose()
                    .to_string();
                if !self
                    .redirects
                    .iter()
                    .any(|origin| location.starts_with(&format!("{origin}/")))
                {
                    break;
                }
                response = self.answer(Request::new(method, location.into()));
            }
            response
        }

        /// What `flow` finds, played against the recording.
        fn run<F: Flow<Error = Error>>(&self, mut flow: F) -> Result<F::Output, Error> {
            let mut request = flow.start();
            loop {
                let response = self.following(request);
                match flow.answer(response)? {
                    Step::Send(next) => request = next,
                    Step::Done(found) => return Ok(found),
                }
            }
        }

        fn finish(self) {
            if let Err(strayed) = self.replay.finish() {
                panic!("{}: {strayed}", self.name);
            }
        }
    }

    #[test]
    fn an_anonymous_pull_reads_the_image_of_a_platform_and_its_config() {
        let reference = Reference::parse("alpine:3.20").unwrap();
        let registry = Registry::of(&reference);
        let replay = Conversation::of("pull-anonymous.cassette", &registry);
        let mut session = Session::pull(&registry, reference.repository()).unwrap();
        let platform = Platform::parse("linux/aarch64").unwrap();
        let resolved = replay
            .run(session.image(&reference.target(), platform).unwrap())
            .unwrap()
            .unwrap();
        let platforms: Vec<String> = resolved
            .index()
            .unwrap()
            .platforms()
            .map(ToString::to_string)
            .collect();
        assert_eq!(platforms, ["linux/amd64", "linux/arm64"]);
        // The index's digest is its bytes', not the one the registry claimed.
        assert_ne!(
            resolved.index_digest().unwrap().to_string(),
            Digest::sha256(b"claimed").to_string()
        );
        let config = resolved.image().config().clone();
        let bytes = replay
            .run(session.blob(config.digest(), Some(config.size())).unwrap())
            .unwrap()
            .unwrap();
        assert!(String::from_utf8(bytes).unwrap().contains("arm64"));
        replay.finish();
    }

    #[test]
    fn tags_are_listed_page_by_page() {
        let reference = Reference::parse("ghcr.io/owner/app").unwrap();
        let registry = Registry::of(&reference).limits(Limits::default().page(2));
        let replay = Conversation::of("tags-paged.cassette", &registry);
        let mut session = Session::pull(&registry, reference.repository()).unwrap();
        let tags = replay.run(session.tags()).unwrap().unwrap();
        let tags: Vec<String> = tags.entries().iter().map(ToString::to_string).collect();
        assert_eq!(tags, ["1.0", "1.1", "2.0"]);
        replay.finish();
    }

    #[test]
    fn an_artifact_is_pushed_blob_by_blob_then_tagged() {
        let registry = Registry::at("https://registry.example")
            .unwrap()
            .credentials(
                Credentials::new("robot", &Secret::new("robot-password".to_owned())).unwrap(),
            );
        let replay = Conversation::of("push-artifact.cassette", &registry);
        let mut session = Session::push(&registry, "acme/notes").unwrap();
        let config = replay
            .run(session.upload(media::OCI_EMPTY, media::EMPTY_JSON.to_vec()))
            .unwrap();
        assert_eq!(config, Artifact::config());
        let layer = replay
            .run(session.upload(
                "application/vnd.example.notes.v1+gzip",
                b"notes of a run".to_vec(),
            ))
            .unwrap();
        let manifest = Artifact::new("application/vnd.example.notes.v1")
            .layer(layer)
            .manifest();
        let digest = replay
            .run(
                session
                    .put("run-1", media::OCI_MANIFEST, manifest.clone())
                    .unwrap(),
            )
            .unwrap();
        assert_eq!(
            digest,
            Descriptor::of(media::OCI_MANIFEST, &manifest)
                .digest()
                .clone()
        );
        replay.finish();
    }

    #[test]
    fn a_registry_that_takes_basic_is_sent_the_credentials() {
        let registry = Registry::at("http://localhost:5000").unwrap().credentials(
            Credentials::new("team", &Secret::new("team-password".to_owned())).unwrap(),
        );
        let replay = Conversation::of("basic-auth.cassette", &registry);
        let mut session = Session::pull(&registry, "team/app").unwrap();
        let fetched = replay
            .run(session.manifest("stable").unwrap())
            .unwrap()
            .unwrap();
        assert_eq!(fetched.manifest().form(), Form::Image);
        let Manifest::Image(image) = fetched.manifest() else {
            panic!("an index");
        };
        assert_eq!(image.media_type(), media::DOCKER_MANIFEST);
        replay.finish();
    }

    #[test]
    fn a_redirect_a_client_hands_back_is_followed_by_the_flow_without_the_credential() {
        let reference = Reference::parse("alpine:3.20").unwrap();
        let registry = Registry::of(&reference);
        let replay = Conversation::of("pull-anonymous.cassette", &registry).unfollowed();
        let mut session = Session::pull(&registry, reference.repository()).unwrap();
        let platform = Platform::parse("linux/aarch64").unwrap();
        let resolved = replay
            .run(session.image(&reference.target(), platform).unwrap())
            .unwrap()
            .unwrap();
        let config = resolved.image().config().clone();
        let bytes = replay
            .run(session.blob(config.digest(), Some(config.size())).unwrap())
            .unwrap()
            .unwrap();
        assert!(String::from_utf8(bytes).unwrap().contains("arm64"));
        replay.finish();
    }

    #[test]
    fn a_blob_redirected_to_an_origin_not_given_is_refused() {
        let reference = Reference::parse("ghcr.io/owner/app").unwrap();
        let registry = Registry::of(&reference);
        let replay = Conversation::of("redirect-refused.cassette", &registry);
        let mut session = Session::pull(&registry, reference.repository()).unwrap();
        let config = Artifact::config();
        let error = replay
            .run(session.blob(config.digest(), Some(config.size())).unwrap())
            .unwrap_err();
        assert_eq!(error.reason(), Kind::Redirected);
        assert_eq!(error.origin(), Some("https://elsewhere.example"));
        assert!(!error.to_string().contains("opaque"));
        replay.finish();
    }

    #[test]
    fn a_blob_is_asked_after_with_a_head_through_the_redirect_the_registry_gives() {
        let reference = Reference::parse("ghcr.io/owner/app").unwrap();
        let registry = Registry::of(&reference);
        let replay = Conversation::of("blob-exists.cassette", &registry);
        let mut session = Session::pull(&registry, reference.repository()).unwrap();
        let config = Artifact::config();
        let held = replay.run(session.exists(config.digest())).unwrap();
        assert_eq!(held, Some(config.size()));
        let missing = Digest::sha256(b"notes of a run");
        assert_eq!(replay.run(session.exists(&missing)).unwrap(), None);
        replay.finish();
    }

    #[test]
    fn a_blob_is_mounted_from_another_repository_with_a_token_that_reads_it() {
        let registry = Registry::at("https://registry.example")
            .unwrap()
            .credentials(
                Credentials::new("robot", &Secret::new("robot-password".to_owned())).unwrap(),
            );
        let replay = Conversation::of("mount.cassette", &registry);
        let mut session = Session::push(&registry, "acme/notes").unwrap();
        let config = Artifact::config();
        let mounted = replay
            .run(session.mount(config.digest(), "acme/base").unwrap())
            .unwrap();
        assert!(mounted);
        // Another repository to mount from asks for a token that reads it
        // first, and a registry that does not mount begins an upload.
        let layer = Digest::sha256(b"notes of a run");
        let mounted = replay
            .run(session.mount(&layer, "acme/snapshots").unwrap())
            .unwrap();
        assert!(!mounted);
        replay.finish();
    }

    #[test]
    fn a_blob_not_mounted_is_uploaded_to_the_upload_the_registry_began() {
        let registry = Registry::at("https://registry.example")
            .unwrap()
            .credentials(
                Credentials::new("robot", &Secret::new("robot-password".to_owned())).unwrap(),
            );
        let replay = Conversation::of("mount-uploaded.cassette", &registry);
        let mut session = Session::push(&registry, "acme/notes").unwrap();
        let config = Artifact::config();
        let mount = session.mount(config.digest(), "acme/base").unwrap();
        let pushed = replay
            .run(
                mount
                    .or_upload(media::OCI_EMPTY, media::EMPTY_JSON.to_vec())
                    .unwrap(),
            )
            .unwrap();
        assert_eq!(pushed, Pushed::Uploaded(config));
        // A blob the other repository holds is mounted, and none of it sent.
        let notes = b"notes of a run".to_vec();
        let layer = Descriptor::of("application/vnd.example.notes.v1+gzip", &notes);
        let mount = session.mount(layer.digest(), "acme/base").unwrap();
        let pushed = replay
            .run(mount.or_upload(layer.media_type(), notes).unwrap())
            .unwrap();
        assert_eq!(pushed, Pushed::Mounted(layer));
        replay.finish();
    }

    #[test]
    fn a_token_is_asked_for_again_before_it_ends() {
        let clock = FakeClock::default();
        let registry = Registry::at("https://registry.example")
            .unwrap()
            .clock(clock.clone());
        let replay = Conversation::of("token-renewed.cassette", &registry);
        let mut session = Session::pull(&registry, "acme/app").unwrap();
        for _ in 0..2 {
            let fetched = replay
                .run(session.manifest("stable").unwrap())
                .unwrap()
                .unwrap();
            assert_eq!(fetched.manifest().form(), Form::Image);
            // The token lasts a minute, and is not sent in its last seconds.
            clock.advance(TOKEN_LASTS.saturating_sub(TOKEN_MARGIN));
        }
        replay.finish();
    }
}
