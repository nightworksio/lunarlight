//! Which clients are kept, and for how long a connect of each.

use super::*;

/// A host on loopback that keeps each connection open and answers every
/// `GET` on it, and how many connections it accepted.
async fn keeping() -> (u16, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let accepted = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&accepted);
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            counted.fetch_add(1, Ordering::SeqCst);
            tokio::spawn(async move {
                let mut seen = Vec::new();
                while stream.read_buf(&mut seen).await.unwrap_or(0) > 0 {
                    while let Some(end) = seen.windows(4).position(|four| four == b"\r\n\r\n") {
                        seen.drain(..end.saturating_add(4));
                        let kept = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok";
                        stream.write_all(kept.as_bytes()).await.unwrap();
                    }
                }
            });
        }
    });
    (port, accepted)
}

#[tokio::test]
async fn an_unheld_request_is_sent_on_the_kept_connections_unless_its_connect_is_shorter() {
    let client = internal();
    let (port, accepted) = keeping().await;
    let url = format!("http://127.0.0.1:{port}/");
    let policy = Policy::STANDARD.connect.get();
    let asking = |connect: Option<Duration>| Request {
        connect,
        ..get(&url)
    };
    // None of its own, the policy's, or longer: the one kept connection.
    for connect in [None, Some(policy), Some(policy * 2)] {
        assert_eq!(body_of(&client, asking(connect)).await, "ok");
    }
    assert_eq!(accepted.load(Ordering::SeqCst), 1);
    // Shorter: a client of that time, and a connection of its own, which
    // the same time asked again keeps.
    for _ in 0..3 {
        assert_eq!(body_of(&client, asking(Some(policy / 2))).await, "ok");
    }
    assert_eq!(accepted.load(Ordering::SeqCst), 2);
    assert_eq!(client.shorter_kept(), [step(policy / 2)]);
    // Another shorter time is another client.
    assert_eq!(body_of(&client, asking(Some(policy / 4))).await, "ok");
    assert_eq!(accepted.load(Ordering::SeqCst), 3);
}

#[tokio::test]
async fn no_more_clients_of_a_shorter_connect_are_kept_than_a_few_and_the_one_used_longest_ago_goes()
 {
    let client = internal();
    let (port, accepted) = keeping().await;
    let url = format!("http://127.0.0.1:{port}/");
    let asking = |millis: u64| Request {
        connect: Some(Duration::from_millis(millis)),
        ..get(&url)
    };
    // Steps of 896, 1792, 2560, 3584 and 4096 ms.
    for millis in [1_000, 2_000, 3_000, 4_000, 1_000, 5_000] {
        assert_eq!(body_of(&client, asking(millis)).await, "ok");
    }
    // 1 s was used again before 5 s came, so 2 s went.
    let kept = [2_560, 3_584, 896, 4_096].map(Duration::from_millis);
    assert_eq!(client.shorter_kept(), kept);
    assert_eq!(accepted.load(Ordering::SeqCst), 5);
    assert_eq!(body_of(&client, asking(2_000)).await, "ok");
    assert_eq!(accepted.load(Ordering::SeqCst), 6);
}

#[tokio::test]
async fn through_an_egress_a_steady_connect_of_the_caller_s_keeps_one_connection() {
    let policy = Policy::STANDARD.outward(Outward::InternalAllowed);
    let resolver = lunarlight_native::SystemResolver::within(policy.connect.get());
    let egress = lunarlight_egress::Egress::new(internal(), resolver, policy.clone());
    let (port, accepted) = keeping().await;
    let url = format!("http://127.0.0.1:{port}/");
    for connect in [policy.connect.get(), policy.connect.get() * 2] {
        for _ in 0..3 {
            let asking = Request {
                connect: Some(connect),
                ..get(&url)
            };
            let answered = egress.send(asking).await.unwrap();
            assert_eq!(answered.body.as_deref(), Some(&b"ok"[..]));
        }
    }
    assert_eq!(accepted.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn an_unheld_request_s_shorter_connect_holds() {
    let hour = Duration::from_secs(3600);
    let client = http(Policy {
        connect: Timeout::new(hour).unwrap(),
        ..Policy::STANDARD.outward(Outward::InternalAllowed)
    });
    // It takes the connection and never answers the TLS handshake.
    let silent = SilentHost::bound().unwrap();
    let url = format!("https://127.0.0.1:{}/", silent.port());
    let brief = Request {
        connect: Some(Duration::from_millis(200)),
        ..get(&url)
    };
    let sent = tokio::time::timeout(Duration::from_secs(5), client.send(brief)).await;
    let unopened = sent.unwrap().unwrap_err();
    assert_eq!(unopened.unconnected(), Some(UnconnectedKind::TimedOut));
}

#[tokio::test]
async fn a_connect_that_drifts_as_a_deadline_s_does_keeps_one_client() {
    let client = internal();
    let (port, accepted) = keeping().await;
    let url = format!("http://127.0.0.1:{port}/");
    let asking = |micros: u64| Request {
        connect: Some(Duration::from_micros(micros)),
        ..get(&url)
    };
    // What a deadline leaves, less each request: all in the step of 3584 ms.
    for micros in [3_987_400, 3_941_000, 3_902_900, 3_700_000, 3_584_000] {
        assert_eq!(body_of(&client, asking(micros)).await, "ok");
    }
    assert_eq!(client.shorter_kept(), [Duration::from_millis(3_584)]);
    assert_eq!(accepted.load(Ordering::SeqCst), 1);
    // Rounded down, never up: just short of it is the step below.
    assert_eq!(body_of(&client, asking(3_583_999)).await, "ok");
    let kept = [3_584, 3_072].map(Duration::from_millis);
    assert_eq!(client.shorter_kept(), kept);
    assert_eq!(accepted.load(Ordering::SeqCst), 2);
}

#[test]
fn a_connect_rounds_down_to_one_of_four_steps_in_each_doubling() {
    let steps = [
        (0, 0),
        (999, 0),
        (1_000, 1),
        (2_000, 2),
        (3_999, 3),
        (4_000, 4),
        (7_999, 7),
        (8_000, 8),
        (9_999, 8),
        (10_000, 10),
        (2_559_999, 2_048),
        (2_560_000, 2_560),
        (3_987_000, 3_584),
        (4_096_000, 4_096),
    ];
    for (micros, millis) in steps {
        let given = Duration::from_micros(micros);
        assert_eq!(step(given), Duration::from_millis(millis), "{given:?}");
        assert!(step(given) <= given, "{given:?}");
    }
    // The longest time is read as the most milliseconds there are, 7 × 2⁶¹ its step.
    assert_eq!(step(Duration::MAX), Duration::from_millis(7 << 61));
}

#[tokio::test]
async fn a_connect_under_a_millisecond_is_given_up_on_at_once() {
    let hour = Duration::from_secs(3600);
    let client = http(Policy {
        connect: Timeout::new(hour).unwrap(),
        ..Policy::STANDARD.outward(Outward::InternalAllowed)
    });
    // It takes the connection and never answers the TLS handshake.
    let silent = SilentHost::bound().unwrap();
    let url = format!("https://127.0.0.1:{}/", silent.port());
    let under = Request {
        connect: Some(Duration::from_micros(500)),
        ..get(&url)
    };
    // Without the call's own bound the handshake is waited for past the
    // outer one, which is no answer at all.
    let sent = tokio::time::timeout(Duration::from_secs(5), client.send(under)).await;
    let unopened = sent.unwrap().unwrap_err();
    assert_eq!(unopened.unconnected(), Some(UnconnectedKind::TimedOut));
    assert_eq!(client.shorter_kept(), [Duration::ZERO]);
}

#[tokio::test]
async fn a_client_built_while_another_call_kept_one_for_the_same_time_gives_way() {
    let client = internal();
    let (port, accepted) = keeping().await;
    let url = format!("http://127.0.0.1:{port}/");
    let connect = Duration::from_millis(3_584);
    let first = client.unheld(connect).unwrap();
    let response = first.get(&url).send().await.unwrap();
    assert_eq!(response.text().await.unwrap(), "ok");
    // Built by a call that raced the first, and kept by none.
    let raced = builder(&client.policy, &client.tls).build().unwrap();
    let given = client.shorter.keep(connect, raced);
    let response = given.get(&url).send().await.unwrap();
    assert_eq!(response.text().await.unwrap(), "ok");
    // The first call's client, and its connection.
    assert_eq!(client.shorter_kept(), [connect]);
    assert_eq!(accepted.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn requests_held_to_the_same_addresses_keep_their_connections() {
    let client = http(Policy::STANDARD);
    let (port, accepted) = keeping().await;
    let url = format!("http://service.invalid:{port}/");
    let policy = Policy::STANDARD.connect.get();
    // The same set in another order, or with an address twice, is the same
    // client, and its one connection. The client made first answers in its
    // request's order, so this machine is tried first.
    let other = IpAddr::from([127, 0, 0, 2]);
    for addresses in [
        [HERE, other, other],
        [other, HERE, HERE],
        [HERE, other, HERE],
    ] {
        assert_eq!(body_of(&client, held(&url, &addresses)).await, "ok");
    }
    assert_eq!(accepted.load(Ordering::SeqCst), 1);
    assert_eq!(client.held_kept(), [(vec![HERE, other], policy)]);
    // Another set of addresses is another client, and a connection of its
    // own: no pool holds one its requests may not reach.
    assert_eq!(body_of(&client, held(&url, &[HERE])).await, "ok");
    assert_eq!(accepted.load(Ordering::SeqCst), 2);
    let kept = [(vec![HERE, other], policy), (vec![HERE], policy)];
    assert_eq!(client.held_kept(), kept);
}

#[test]
fn a_held_client_is_kept_by_its_set_of_addresses_and_its_step_of_connect() {
    let client = http(Policy::STANDARD);
    let policy = Policy::STANDARD.connect.get();
    let (a, b) = (IpAddr::from([192, 0, 2, 1]), IpAddr::from([192, 0, 2, 2]));
    client.held(&[b, a, b], policy).unwrap();
    client.held(&[a, b], policy * 2).unwrap();
    // What a deadline leaves, a little less each time: one step, rounded
    // down, and the policy's own never rounded.
    client.held(&[a], Duration::from_micros(3_987_400)).unwrap();
    client.held(&[a], Duration::from_millis(3_941)).unwrap();
    let step = Duration::from_millis(3_584);
    assert_eq!(client.held_kept(), [(vec![a, b], policy), (vec![a], step)]);
}

#[test]
fn no_more_held_clients_are_kept_than_a_few_and_the_one_used_longest_ago_goes() {
    let client = http(Policy::STANDARD);
    let connect = Policy::STANDARD.connect.get();
    let at = |last: u8| vec![IpAddr::from([192, 0, 2, last])];
    for last in 0..16 {
        client.held(&at(last), connect).unwrap();
    }
    // The first is used again before a seventeenth comes, so the second goes.
    client.held(&at(0), connect).unwrap();
    client.held(&at(16), connect).unwrap();
    let kept: Vec<_> = client.held_kept().into_iter().map(|(set, _)| set).collect();
    let expected: Vec<_> = (2..16).chain([0, 16]).map(at).collect();
    assert_eq!(HELD, 16);
    assert_eq!(kept, expected);
}
