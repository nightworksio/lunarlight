//! Recording a conversation, and having it again from the file.

#[cfg(test)]
mod tests {
    use std::pin::pin;
    use std::task::Poll;
    use std::time::Duration;

    use lunarlight_cassette::{
        Body, Cassette, Limits, OmittedKind, Part, Recorder, Replay, Scrub, ScrubError, Side,
    };
    use lunarlight_http::{
        Credential, Headers, Http, HttpError, Method, Request, Response, UnansweredKind,
        UnconnectedKind,
    };
    use lunarlight_port::poll_once;
    use lunarlight_redact::{Redactor, Shape};
    use lunarlight_said::Says;
    use lunarlight_secret::{Secret, SecretText};
    use lunarlight_testkit::{ScriptedHttp, StoppedClock, answered};

    const NOTES: &str = "https://api.example/notes";
    const KEY: &str = "hunter2-hunter2";

    fn clock() -> StoppedClock {
        StoppedClock::at("2027-01-15T08:00:00.75Z".parse().unwrap())
    }

    fn asking() -> Request {
        let token = Credential::new(Secret::named("API_TOKEN", KEY)).unwrap();
        Request::new(Method::Get, NOTES.into()).bearer(&token)
    }

    fn answer(body: &str) -> Response {
        Response::new(200, Headers::received([("Content-Type", "a/b")]), body)
    }

    /// A clock that moves while the answer is waited for.
    struct Slow<'c>(&'c ScriptedHttp, &'c StoppedClock);

    impl Http for Slow<'_> {
        async fn send(&self, request: Request) -> Result<Response, HttpError> {
            self.1.advance(Duration::from_millis(48));
            self.0.send(request).await
        }
    }

    #[test]
    fn what_was_recorded_is_replayed_without_the_secret() {
        let http = ScriptedHttp::default()
            .answering(Method::Get, NOTES, answer(&format!("[\"{KEY}\"]")))
            .failing(Method::Get, NOTES, UnansweredKind::TimedOut);
        let recorder = Recorder::new(&http, clock());
        assert!(answered(recorder.send(asking())).unwrap().is_ok());
        assert!(answered(recorder.send(asking())).unwrap().is_err());
        let made = recorder.cassette().unwrap();
        let file = made.to_json().unwrap();
        assert_eq!(
            file,
            include_str!("recording/notes.cassette"),
            "the file is:\n{file}"
        );
        assert_eq!(
            Cassette::from_json(&file, Limits::new()).as_ref(),
            Ok(&made)
        );

        let replay = Replay::new(made);
        let test = Credential::new(Secret::new("test")).unwrap();
        let another = Request::new(Method::Get, NOTES.into()).bearer(&test);
        let played = answered(replay.send(another.clone())).unwrap().unwrap();
        assert_eq!(played, answer("[\"[REDACTED]\"]"));
        let failed = answered(replay.send(another)).unwrap().unwrap_err();
        assert_eq!(failed.unanswered(), UnansweredKind::TimedOut);
        assert_eq!(failed.reason(), "it was recorded as unanswered");
        assert_eq!(replay.finish(), Ok(()));
    }

    /// A client that makes no connection, for the reason it tells.
    struct Down(UnconnectedKind);

    impl Http for Down {
        fn send(
            &self,
            request: Request,
        ) -> impl Future<Output = Result<Response, HttpError>> + Send {
            std::future::ready(Err(HttpError::unconnecting(&request.url, self.0, "down")))
        }
    }

    #[test]
    fn why_no_connection_was_made_is_recorded_and_played_back() {
        for (why, kept) in [
            (UnconnectedKind::TimedOut, Some(UnconnectedKind::TimedOut)),
            (UnconnectedKind::Untrusted, Some(UnconnectedKind::Untrusted)),
            (UnconnectedKind::Other, None),
        ] {
            let recorder = Recorder::new(Down(why), clock());
            answered(recorder.send(asking())).unwrap().unwrap_err();
            let made = recorder.cassette().unwrap();
            assert_eq!(made.exchanges.first().unwrap().unconnected, kept);
            let file = made.to_json().unwrap();
            assert_eq!(file.contains("\"unconnected\": "), kept.is_some(), "{file}");
            let replay = Replay::new(made);
            let failed = answered(replay.send(asking())).unwrap().unwrap_err();
            assert_eq!(failed.unconnected(), Some(why));
            assert_eq!(failed.reason(), "it was recorded as unanswered");
            assert_eq!(replay.finish(), Ok(()));
        }
    }

    #[test]
    fn a_recorder_shows_what_it_wraps_and_nothing_it_recorded() {
        let http = ScriptedHttp::default().answering(Method::Get, NOTES, answer(KEY));
        let recorder = Recorder::new(&http, clock());
        assert!(answered(recorder.send(asking())).unwrap().is_ok());
        let shown = format!("{recorder:?}");
        assert_eq!(shown, format!("Recorder {{ inner: {http:?}, .. }}"));
        assert!(!shown.contains(KEY), "{shown}");
        assert_eq!(http.finish(), Ok(()));
    }

    /// A clock set to `then` while the answer is waited for.
    struct Moved<'c>(&'c ScriptedHttp, &'c StoppedClock, jiff::Timestamp);

    impl Http for Moved<'_> {
        async fn send(&self, request: Request) -> Result<Response, HttpError> {
            self.1.set(self.2);
            self.0.send(request).await
        }
    }

    #[test]
    fn a_time_that_goes_back_is_none_and_one_past_32_bits_the_longest() {
        let began: jiff::Timestamp = "2027-01-15T08:00:00.75Z".parse().unwrap();
        let at = |millis: i64| began + jiff::SignedDuration::from_millis(millis);
        for (then, latency) in [
            (at(-5), 0),
            (at(0), 0),
            (at(0xffff_ffff), u32::MAX),
            (at(0x1_0000_0000), u32::MAX),
        ] {
            let clock = clock();
            let http = ScriptedHttp::default().answering(Method::Get, NOTES, answer(""));
            let recorder = Recorder::new(Moved(&http, &clock, then), clock.clone()).timing();
            answered(recorder.send(asking())).unwrap().unwrap();
            let exchange = recorder.cassette().unwrap().exchanges.remove(0);
            assert_eq!(exchange.latency_ms, Some(latency), "{then}");
            http.finish().unwrap();
        }
    }

    #[test]
    fn a_name_and_a_time_are_written_where_that_was_asked_for() {
        let clock = clock();
        let http = ScriptedHttp::default().answering(Method::Get, NOTES, answer(""));
        let recorder = Recorder::new(Slow(&http, &clock), clock.clone())
            .naming()
            .timing();
        answered(recorder.send(asking())).unwrap().unwrap();
        let exchange = recorder.cassette().unwrap().exchanges.remove(0);
        assert_eq!(exchange.latency_ms, Some(48));
        assert_eq!(
            exchange.request.headers,
            [(
                "Authorization".to_owned(),
                "Bearer [REDACTED:API_TOKEN]".to_owned()
            )]
        );
        assert_eq!(http.finish(), Ok(()));
    }

    #[test]
    fn a_secret_that_survives_is_not_handed_over() {
        let echoed = KEY.replace('-', "&#45;");
        let http = ScriptedHttp::default().answering(Method::Get, NOTES, answer(&echoed));
        let recorder = Recorder::new(&http, clock());
        answered(recorder.send(asking())).unwrap().unwrap();
        let Err(ScrubError::Leak(leaks)) = recorder.cassette() else {
            panic!("the secret is in the recording");
        };
        let places: Vec<(usize, Part)> = leaks
            .places()
            .iter()
            .map(|place| (place.exchange, place.part.clone()))
            .collect();
        assert_eq!(places, [(0, Part::Body { of: Side::Response })]);
        assert_eq!(
            leaks.places()[0].said().json(),
            r#"{"id":"cassette.place.body.response","arguments":{"exchange":0}}"#
        );
        assert!(!format!("{recorder:?}").contains(KEY));
        assert_eq!(http.finish(), Ok(()));
    }

    #[test]
    fn a_body_that_is_a_secret_or_was_not_read_is_left_out() {
        let http = ScriptedHttp::default().answering(Method::Post, NOTES, answer("long"));
        let recorder = Recorder::new(&http, clock());
        let request = Request::new(Method::Post, NOTES.into())
            .sealed_body("a=b")
            .at_most(3);
        answered(recorder.send(request)).unwrap().unwrap();
        let exchange = recorder.cassette().unwrap().exchanges.remove(0);
        assert_eq!(exchange.request.body, Body::Omitted(OmittedKind::Secret));
        let body = exchange.answer.unwrap().body;
        assert_eq!(body, Body::Omitted(OmittedKind::TooLong));
        assert_eq!(http.finish(), Ok(()));
    }

    #[test]
    fn a_request_no_client_sends_is_neither_sent_nor_recorded() {
        let http = ScriptedHttp::default()
            .failing(Method::Get, NOTES, UnansweredKind::Unsendable)
            .answering(Method::Get, NOTES, answer("[]"));
        let recorder = Recorder::new(&http, clock());
        let mut held = asking();
        held.addresses = Some(vec![]);
        let refused = answered(recorder.send(held.clone())).unwrap().unwrap_err();
        assert_eq!(refused.unanswered(), UnansweredKind::Unsendable);
        assert_eq!(Some(refused), held.unsendable());
        let unwritten = asking().identified("bot\n1");
        let refused = answered(recorder.send(unwritten.clone())).unwrap();
        assert_eq!(refused.err(), unwritten.unsendable());
        // One the client it sends through answers so is not kept either.
        let unsent = answered(recorder.send(asking())).unwrap().unwrap_err();
        assert_eq!(unsent.unanswered(), UnansweredKind::Unsendable);
        assert!(answered(recorder.send(asking())).unwrap().is_ok());
        let made = recorder.cassette().unwrap();
        assert_eq!(made.exchanges.len(), 1);
        assert!(made.exchanges[0].answer.is_ok());
        assert_eq!(http.finish(), Ok(()));
    }

    /// The format names no way to go unanswered for a request that is
    /// never sent, so a cassette that holds one is not written.
    #[test]
    fn a_cassette_holding_a_request_no_client_sends_is_not_written() {
        let http = ScriptedHttp::default().failing(Method::Get, NOTES, UnansweredKind::Broken);
        let recorder = Recorder::new(&http, clock());
        answered(recorder.send(asking())).unwrap().unwrap_err();
        let mut made = recorder.cassette().unwrap();
        assert!(made.to_json().is_ok());
        made.exchanges[0].answer = Err(UnansweredKind::Unsendable);
        assert!(made.to_json().is_err());
        assert_eq!(http.finish(), Ok(()));
    }

    #[test]
    fn a_request_nobody_waited_for_is_not_recorded() {
        let http = ScriptedHttp::default();
        let recorder = Recorder::new(&http, clock());
        drop(recorder.send(asking()));
        let empty = recorder.cassette().unwrap();
        assert_eq!(empty.exchanges, []);
        assert_eq!(
            empty.recorded_at.unwrap().to_string(),
            "2027-01-15T08:00:00Z"
        );
        assert_eq!(http.finish(), Ok(()));
    }

    #[test]
    fn a_time_the_format_does_not_write_leaves_the_recording_undated() {
        let dated = |at: &str| {
            let http = ScriptedHttp::default().answering(Method::Get, NOTES, answer("ok"));
            let recorder = Recorder::new(&http, StoppedClock::at(at.parse().unwrap()));
            assert!(answered(recorder.send(asking())).unwrap().is_ok());
            let made = recorder.cassette().unwrap();
            assert_eq!(made.exchanges.len(), 1);
            assert_eq!(http.finish(), Ok(()));
            made.recorded_at.map(|at| at.to_string())
        };
        assert_eq!(dated("-009999-01-02T01:59:59Z"), None);
        assert_eq!(dated("-000001-12-31T23:59:59Z"), None);
        let first = "0000-01-01T00:00:00Z";
        assert_eq!(dated(first).as_deref(), Some(first));
    }

    /// A request is recorded where it was made, not where it was answered.
    #[test]
    fn the_exchanges_are_in_the_order_they_were_asked_in() {
        struct Waiting;
        impl Http for Waiting {
            async fn send(&self, request: Request) -> Result<Response, HttpError> {
                let mut waited = request.method == Method::Post;
                std::future::poll_fn(|_| {
                    let first = std::mem::replace(&mut waited, false);
                    if first {
                        Poll::Pending
                    } else {
                        Poll::Ready(())
                    }
                })
                .await;
                Ok(answer(""))
            }
        }
        let recorder = Recorder::new(Waiting, clock());
        let mut first = pin!(recorder.send(Request::new(Method::Post, NOTES.into())));
        assert!(poll_once(first.as_mut()).is_pending());
        answered(recorder.send(asking())).unwrap().unwrap();
        let methods = || -> Vec<String> {
            let exchanges = recorder.cassette().unwrap().exchanges;
            exchanges
                .into_iter()
                .map(|exchange| exchange.request.method)
                .collect()
        };
        assert_eq!(methods(), ["GET"]);
        assert!(poll_once(first.as_mut()).is_ready());
        assert_eq!(methods(), ["POST", "GET"]);
    }

    #[test]
    fn what_no_reader_takes_is_refused() {
        let url = "ftp://api.example/";
        let http = ScriptedHttp::default().answering(Method::Get, url, answer(""));
        let recorder = Recorder::new(&http, clock()).scrubbing(Scrub::default().at_most(0));
        answered(recorder.send(Request::new(Method::Get, url.into())))
            .unwrap()
            .unwrap();
        assert!(matches!(recorder.cassette(), Err(ScrubError::Format(_))));
        assert_eq!(http.finish(), Ok(()));
    }

    /// A login that cannot be left out so that every reader finds the one
    /// host after it is kept, and the recording that would hold it is
    /// refused, without the login in the refusal.
    #[test]
    fn a_login_that_cannot_be_left_out_is_not_written() {
        for url in [
            "https:reader@api.example/",
            "https://reader@api.example\\x/",
        ] {
            let http = ScriptedHttp::default().answering(Method::Get, url, answer(""));
            let recorder = Recorder::new(&http, clock());
            answered(recorder.send(Request::new(Method::Get, url.into())))
                .unwrap()
                .unwrap();
            let refused = recorder.cassette().unwrap_err();
            assert!(matches!(refused, ScrubError::Format(_)), "{url}");
            assert!(
                !format!("{refused} {refused:?}").contains("reader"),
                "{url}"
            );
            assert_eq!(http.finish(), Ok(()), "{url}");
        }
    }

    /// A server's header with a space at its end, or one the reader of a
    /// recording refuses as it is, leaves the recording one it reads back.
    #[test]
    fn a_header_received_is_written_as_a_field_value_or_left_out() {
        let padded = Response::new(
            200,
            Headers::received([
                ("X-Note", "7 "),
                ("X-Padded", "\t a b \t"),
                ("X-Name", "Zo\u{eb}"),
                ("X-Control", "a\u{1}b"),
                ("X Spaced", "c"),
                ("X-Blank", "  "),
                ("Content-Type", "a/b"),
            ]),
            "",
        );
        let http = ScriptedHttp::default().answering(Method::Get, NOTES, padded);
        let names = [
            "X-Note",
            "X-Padded",
            "X-Name",
            "X-Control",
            "X Spaced",
            "X-Blank",
        ];
        let scrub = names
            .iter()
            .fold(Scrub::default(), |scrub, name| scrub.keeping(name));
        let recorder = Recorder::new(&http, clock()).scrubbing(scrub);
        let mut asked = Request::new(Method::Get, NOTES.into());
        asked.headers = Headers::received([("Content-Type", "a/b "), ("Date", "\0")]);
        // Refused as every client refuses it, and never sent, so not recorded.
        assert!(answered(recorder.send(asked)).unwrap().is_err());
        answered(recorder.send(Request::new(Method::Get, NOTES.into())))
            .unwrap()
            .unwrap();
        let made = recorder.cassette().unwrap();
        assert_eq!(made.exchanges.len(), 1);
        let held = |headers: &[(String, String)]| {
            headers
                .iter()
                .map(|(name, value)| format!("{name}: {value}"))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            held(&made.exchanges[0].answer.as_ref().unwrap().headers),
            [
                "X-Note: 7",
                "X-Padded: a b",
                "X-Name: Zo\u{eb}",
                "X-Blank: ",
                "Content-Type: a/b",
            ]
        );
        let file = made.to_json().unwrap();
        assert_eq!(Cassette::from_json(&file, Limits::new()), Ok(made));
        assert_eq!(http.finish(), Ok(()));
    }

    #[test]
    fn what_strayed_is_shown_without_its_credentials() {
        let file = include_str!("recording/notes.cassette");
        let replay = Replay::new(Cassette::from_json(file, Limits::new()).unwrap());
        let signed = SecretText::plain(format!("{NOTES}/")).and_secret(Secret::new(KEY));
        let refused = answered(replay.send(Request::new(Method::Put, signed)))
            .unwrap()
            .unwrap_err();
        assert_eq!(refused.unanswered(), UnansweredKind::Refused);
        assert_eq!(refused.reason(), "the cassette holds no answer to it");
        let strayed = replay.finish().unwrap_err();
        assert_eq!(strayed.kind(), "strayed");
        assert_eq!(
            strayed.to_string(),
            "what was asked is not what the cassette holds\n\
             - asked, and not recorded: PUT https://api.example/notes/[REDACTED]\n\
             - recorded, and not asked: GET https://api.example/notes (exchange 0)\n\
             - recorded, and not asked: GET https://api.example/notes (exchange 1)"
        );
        assert_eq!(format!("{strayed:?}"), strayed.to_string());
        let lines: Vec<String> = strayed.lines().map(|line| line.said().json()).collect();
        let unused = |exchange: usize| {
            format!(
                r#"{{"id":"cassette.strayed.unused","arguments":{{"request":null,"exchange":{exchange}}}}}"#
            )
        };
        assert_eq!(
            lines,
            [
                r#"{"id":"cassette.strayed.unmatched","arguments":{"request":null}}"#.to_owned(),
                unused(0),
                unused(1),
            ]
        );
    }

    /// A request with a header no client writes is refused as every client
    /// refuses it, and asks nothing of the cassette.
    #[test]
    fn a_request_no_client_sends_is_refused_as_every_client_refuses_it() {
        let file = include_str!("recording/notes.cassette");
        let replay = Replay::new(Cassette::from_json(file, Limits::new()).unwrap()).repeating();
        for unsent in [
            asking().identified("bot\n1"),
            asking().header("X Id", SecretText::plain("1")),
            asking().header("X-Id", SecretText::secret(Secret::new(" a".to_owned()))),
        ] {
            let refused = answered(replay.send(unsent.clone())).unwrap().unwrap_err();
            assert_eq!(Some(refused), unsent.unsendable(), "{unsent}");
        }
        assert_eq!(replay.finish(), Ok(()), "nothing was asked of it");
    }

    /// A webhook's URL is its credential, and a caller that holds it as a
    /// plain text, with no secret in it, is still kept from writing it.
    #[test]
    fn a_secret_in_a_urls_path_is_not_written_and_still_replays() {
        let hook = ["https://hooks", ".slack.com/services/T0ABCDEFG/B0ABCDEFG/"].concat();
        let reset = "https://app.example/password/reset/";
        let secret = ["n0tAr3al", "Sec4etF0rAnyW3bh"].concat();
        let (posted, opened) = (format!("{hook}{secret}"), format!("{reset}{secret}"));
        let http = ScriptedHttp::default()
            .answering(Method::Post, posted.as_str(), answer("ok"))
            .answering(Method::Get, opened.as_str(), answer("<form>"));
        let mut shapes = Shape::standard().unwrap();
        shapes.push(Shape::segment_after("reset", "/password/reset/").unwrap());
        let scrub = Scrub::default().redacting(Redactor::builder().shapes(shapes));
        let recorder = Recorder::new(&http, clock()).scrubbing(scrub);
        let sent = |method, url: &str| Request::new(method, url.into()).body("{}");
        answered(recorder.send(sent(Method::Post, &posted)))
            .unwrap()
            .unwrap();
        answered(recorder.send(sent(Method::Get, &opened)))
            .unwrap()
            .unwrap();
        let made = recorder.cassette().unwrap();
        let urls: Vec<&str> = made
            .exchanges
            .iter()
            .map(|one| one.request.url.as_str())
            .collect();
        assert_eq!(
            urls,
            [format!("{hook}[REDACTED]"), format!("{reset}[REDACTED]")]
        );
        assert!(!made.to_json().unwrap().contains(&secret));

        let replay = Replay::new(made);
        let other = ["s3cond", "Sec4etF0rAnyW3bh"].concat();
        let again = |method, url: String| answered(replay.send(sent(method, &url)));
        assert!(
            again(Method::Post, format!("{hook}{other}"))
                .unwrap()
                .is_ok()
        );
        assert!(
            again(Method::Get, format!("{reset}{other}"))
                .unwrap()
                .is_ok()
        );
        assert_eq!(replay.finish(), Ok(()));
    }

    /// The port's promises about what a request says of itself.
    #[test]
    fn a_request_is_kept_to_its_length_and_its_addresses() {
        let file = include_str!("recording/notes.cassette");
        let replay = Replay::new(Cassette::from_json(file, Limits::new()).unwrap());
        let mut held = asking();
        held.addresses = Some(vec![]);
        let refused = answered(replay.send(held.clone())).unwrap().unwrap_err();
        assert_eq!(Some(refused), held.unsendable());
        held.addresses = Some(vec![[192, 0, 2, 1].into()]);
        assert_eq!(
            answered(replay.send(held.at_most(3)))
                .unwrap()
                .unwrap()
                .body,
            None
        );
        assert_eq!(replay.finish().unwrap_err().unmatched(), [] as [&str; 0]);
        drop(replay.send(asking()));
        assert_eq!(
            replay.finish().unwrap_err().unused().len(),
            1,
            "it was not sent"
        );
    }
}
