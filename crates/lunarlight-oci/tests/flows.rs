//! The flows held to recorded conversations with registries.
//!
//! Each file of `tests/cassettes/` is a cassette, in the format of
//! `schemas/cassette.schema.json`, of one conversation. A flow's every
//! request is held to the next recorded one, its method, its URL, its
//! headers with their secrets redacted as a recorder writes them, and its
//! body, and is handed that one's response. A redirect to an origin the
//! registry lists is followed through the file, as a client that follows
//! redirects to those alone would, and sends no credential along; any
//! other redirect is the answer.

#[cfg(test)]
mod replay {
    use std::collections::VecDeque;

    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use lunarlight_http::{Headers, Request, Response};
    use lunarlight_oci::{
        Artifact, Credentials, Descriptor, Digest, Error, Flow, Form, Kind, Limits, Manifest,
        Platform, Reference, Registry, Session, Step, media,
    };
    use lunarlight_secret::Secret;
    use serde::Deserialize;

    #[derive(Deserialize)]
    struct Cassette {
        version: u8,
        exchanges: Vec<Exchange>,
    }

    #[derive(Deserialize)]
    struct Exchange {
        request: Recorded,
        response: Answered,
    }

    #[derive(Deserialize)]
    struct Recorded {
        method: String,
        url: String,
        headers: Vec<String>,
        body: Body,
    }

    #[derive(Deserialize)]
    struct Answered {
        status: u16,
        headers: Vec<String>,
        body: Body,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "lowercase")]
    enum Body {
        Text(Vec<String>),
        Base64(String),
    }

    impl Body {
        fn bytes(&self) -> Vec<u8> {
            match self {
                Self::Text(pieces) => pieces.concat().into_bytes(),
                Self::Base64(encoded) => STANDARD.decode(encoded).unwrap(),
            }
        }
    }

    /// A cassette, replayed exchange by exchange.
    struct Replay {
        name: String,
        exchanges: VecDeque<Exchange>,
        redirects: Vec<String>,
    }

    impl Replay {
        fn of(name: &str, registry: &Registry) -> Self {
            let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/cassettes");
            let files = lunarlight_testkit::vectors::files(directory).unwrap();
            let (_, bytes) = files.into_iter().find(|(file, _)| file == name).unwrap();
            let cassette: Cassette = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(cassette.version, 1);
            Self {
                name: name.to_owned(),
                exchanges: cassette.exchanges.into(),
                redirects: registry.redirects().to_vec(),
            }
        }

        /// The recorded response to `request`, which is held to the recording.
        fn answer(&mut self, request: &Request) -> Response {
            let exchange = self
                .exchanges
                .pop_front()
                .unwrap_or_else(|| panic!("{}: {request} was not recorded", self.name));
            let recorded = &exchange.request;
            let headers: Vec<String> = request
                .headers
                .iter()
                .map(|(name, value)| format!("{name}: {}", value.redacted()))
                .collect();
            let sent = (
                request.method.as_str(),
                request.url.expose().to_string(),
                headers,
                request.body.clone(),
            );
            let expected = (
                recorded.method.as_str(),
                recorded.url.clone(),
                recorded.headers.clone(),
                recorded.body.bytes(),
            );
            assert_eq!(sent, expected, "{}", self.name);
            let answered = &exchange.response;
            let headers = answered
                .headers
                .iter()
                .map(|header| header.split_once(": ").unwrap());
            Response::new(
                answered.status,
                Headers::received(headers),
                answered.body.bytes(),
            )
        }

        /// The answer to `request` from a client that follows a redirect to the
        /// registry's own redirects, and sends no credential there.
        fn following(&mut self, request: &Request) -> Response {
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
                response = self.answer(&Request::new(request.method, location.into()));
            }
            response
        }

        /// What `flow` finds, played against the recording.
        fn run<F: Flow>(&mut self, mut flow: F) -> Result<F::Output, Error> {
            let mut request = flow.start();
            loop {
                let response = self.following(&request);
                match flow.answer(response)? {
                    Step::Send(next) => request = next,
                    Step::Done(found) => return Ok(found),
                }
            }
        }

        fn finish(self) {
            assert!(
                self.exchanges.is_empty(),
                "{}: {} exchanges were not asked for",
                self.name,
                self.exchanges.len()
            );
        }
    }

    #[test]
    fn an_anonymous_pull_reads_the_image_of_a_platform_and_its_config() {
        let reference = Reference::parse("alpine:3.20").unwrap();
        let registry = Registry::of(&reference);
        let mut replay = Replay::of("pull-anonymous.cassette", &registry);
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
        let mut replay = Replay::of("tags-paged.cassette", &registry);
        let mut session = Session::pull(&registry, reference.repository()).unwrap();
        let tags = replay.run(session.tags()).unwrap().unwrap();
        let tags: Vec<String> = tags.iter().map(ToString::to_string).collect();
        assert_eq!(tags, ["1.0", "1.1", "2.0"]);
        replay.finish();
    }

    #[test]
    fn an_artifact_is_pushed_blob_by_blob_then_tagged() {
        let registry = Registry::at("https://registry.example")
            .unwrap()
            .credentials(Credentials::new(
                "robot",
                Secret::new("robot-password".to_owned()),
            ));
        let mut replay = Replay::of("push-artifact.cassette", &registry);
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
        let registry =
            Registry::at("http://localhost:5000")
                .unwrap()
                .credentials(Credentials::new(
                    "team",
                    Secret::new("team-password".to_owned()),
                ));
        let mut replay = Replay::of("basic-auth.cassette", &registry);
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
    fn a_blob_redirected_to_an_origin_not_given_is_refused() {
        let reference = Reference::parse("ghcr.io/owner/app").unwrap();
        let registry = Registry::of(&reference);
        let mut replay = Replay::of("redirect-refused.cassette", &registry);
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
}
