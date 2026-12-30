use std::time::Duration;

use lunarlight_crypto::Digest;
use lunarlight_http::Plain;
use lunarlight_testkit::StoppedClock;

use super::*;

fn key(byte: u8) -> SharedKey {
    SharedKey::new(Secret::new(vec![byte; FEWEST_KEY_BYTES])).unwrap()
}

fn grants(route: &str, now: &str) -> Grants<StoppedClock> {
    Grants::new(key(7), route, StoppedClock::at(now.parse().unwrap())).unwrap()
}

/// The grants of one route at noon.
fn noon() -> Grants<StoppedClock> {
    grants("files", "2026-12-26T12:00:00Z")
}

fn minute() -> Lifetime {
    Lifetime::new(Duration::from_secs(60)).unwrap()
}

fn path() -> Below {
    Below::new("in/a.png").unwrap()
}

/// A grant of `claims` as they stand, under `header` and the key of
/// [`grants`].
fn signed(header: &str, claims: &str) -> String {
    let input = signing_input(header.as_bytes(), claims.as_bytes());
    compact(&input, &hmac(&key(7), Hash::Sha256, input.as_bytes()))
}

#[test]
fn a_grant_lets_one_method_be_used_on_one_file() {
    let grants = noon();
    let (read, expires) = grants.grant(&Granted::Read, &path(), minute()).unwrap();
    assert_eq!(expires, 1_798_286_460);
    let read = read.expose();
    assert_eq!(grants.check(read, "GET", &path()), Ok(Granted::Read));
    for method in ["PUT", "HEAD", "get", ""] {
        let refused = grants.check(read, method, &path());
        assert_eq!(refused, Err(GrantError::Method), "{method}");
    }
    let other = Below::new("in/b.png").unwrap();
    assert_eq!(grants.check(read, "GET", &other), Err(GrantError::Path));

    let upload = Upload::new("image/png", 5);
    for upload in [upload.clone(), upload.sha256([9; 32])] {
        let write = Granted::Write(upload);
        let (grant, _) = grants.grant(&write, &path(), minute()).unwrap();
        assert_eq!(grants.check(grant.expose(), "PUT", &path()), Ok(write));
        let read = grants.check(grant.expose(), "GET", &path());
        assert_eq!(read, Err(GrantError::Method));
    }
}

#[test]
fn a_grant_holds_until_the_second_it_expires_at_and_for_its_own_route() {
    let (grant, _) = noon().grant(&Granted::Read, &path(), minute()).unwrap();
    let at = |now: &str| grants("files", now).check(grant.expose(), "GET", &path());
    assert_eq!(at("2026-12-26T12:00:59.999Z"), Ok(Granted::Read));
    assert_eq!(at("2026-12-26T12:01:00Z"), Err(GrantError::Expired));
    let other = grants("backups", "2026-12-26T12:00:00Z");
    let refused = other.check(grant.expose(), "GET", &path());
    assert_eq!(refused, Err(GrantError::Route));
}

#[test]
fn a_grant_that_was_changed_or_signed_with_another_key_is_forged() {
    let grants = noon();
    let (grant, _) = grants.grant(&Granted::Read, &path(), minute()).unwrap();
    let grant = grant.expose();
    let clock = StoppedClock::at("2026-12-26T12:00:00Z".parse().unwrap());
    let elsewhere = Grants::new(key(8), "files", clock).unwrap();
    let refused = elsewhere.check(grant, "GET", &path());
    assert_eq!(refused, Err(GrantError::Forged));
    // Signed for longer, with the signature it had.
    let (later, _) = grants
        .grant(
            &Granted::Read,
            &path(),
            Lifetime::new(Lifetime::MOST).unwrap(),
        )
        .unwrap();
    let (claims, _) = later.expose().rsplit_once('.').unwrap();
    let (_, signature) = grant.rsplit_once('.').unwrap();
    for forged in [
        format!("{claims}.{signature}"),
        format!("{claims}."),
        format!("{}.AAAA", grant.rsplit_once('.').unwrap().0),
    ] {
        let refused = grants.check(&forged, "GET", &path());
        assert_eq!(refused, Err(GrantError::Forged));
    }
}

#[test]
fn a_text_that_is_no_grant_is_refused_whoever_signed_it() {
    let grants = noon();
    let claims = r#"{"aud":"files","exp":1798286460,"htm":"GET","path":"in/a.png"}"#;
    assert_eq!(
        grants.check(&signed(HEADER, claims), "GET", &path()),
        Ok(Granted::Read)
    );
    let put = claims.replace("GET", "PUT");
    let with = |more: &str| put.replace('}', &format!(",{more}}}"));
    let delete = claims.replace("GET", "DELETE");
    for (header, claims, method, kind) in [
        // Another type of token, another algorithm, and none.
        (
            r#"{"alg":"HS256","typ":"JWT"}"#,
            claims.to_owned(),
            "GET",
            GrantError::Malformed,
        ),
        (
            r#"{"alg":"none","typ":"files-grant+jwt"}"#,
            claims.to_owned(),
            "GET",
            GrantError::Malformed,
        ),
        // No time it ends, and nothing an upload is held to.
        (
            HEADER,
            claims.replace("exp", "nbf"),
            "GET",
            GrantError::Malformed,
        ),
        (HEADER, "[]".to_owned(), "GET", GrantError::Malformed),
        (HEADER, put.clone(), "PUT", GrantError::Malformed),
        (
            HEADER,
            with(r#""media":"image/png""#),
            "PUT",
            GrantError::Malformed,
        ),
        (HEADER, with(r#""most":1"#), "PUT", GrantError::Malformed),
        (
            HEADER,
            with(r#""media":"image/png","most":1,"sha256":"AAAA""#),
            "PUT",
            GrantError::Malformed,
        ),
        // A method nothing is granted for.
        (HEADER, delete, "DELETE", GrantError::Method),
    ] {
        let refused = grants.check(&signed(header, &claims), method, &path());
        assert_eq!(refused, Err(kind), "{header} {claims}");
    }
    for text in ["", "a.b", "a.b.c"] {
        let refused = grants.check(text, "GET", &path());
        assert_eq!(refused, Err(GrantError::Malformed), "{text}");
    }
}

#[test]
fn a_grant_is_made_within_its_bounds() {
    let short = SharedKey::new(Secret::new(vec![7; FEWEST_KEY_BYTES - 1])).unwrap();
    let clock = || StoppedClock::at("2026-12-26T12:00:00Z".parse().unwrap());
    let refused = Grants::new(short, "files", clock()).err();
    assert_eq!(refused, Some(GrantError::Key));

    let write = |media: &str| Granted::Write(Upload::new(media, u64::MAX));
    for media in ["", "png", "text/plain; a=\"é\"", "text/plain; a=\"\t\""] {
        let error = noon().grant(&write(media), &path(), minute()).unwrap_err();
        assert_eq!(error.reason(), LinkErrorKind::MediaType, "{media}");
    }
    // As it is written again, with a space before the parameter, one is as
    // long as is read and the other a byte longer.
    let long = |length: usize| format!("a/b;x={}", "a".repeat(length));
    assert!(noon().grant(&write(&long(1017)), &path(), minute()).is_ok());
    let error = noon().grant(&write(&long(1018)), &path(), minute());
    assert_eq!(error.unwrap_err().reason(), LinkErrorKind::MediaType);
    // More bytes than a claim counts are as many as one does.
    let (grant, _) = noon().grant(&write("a/b"), &path(), minute()).unwrap();
    let most = Upload::new("a/b", i64::MAX.unsigned_abs());
    assert_eq!(
        noon().check(grant.expose(), "PUT", &path()),
        Ok(Granted::Write(most))
    );
}

#[test]
fn a_path_as_long_as_a_grant_takes_is_taken_and_one_longer_is_not() {
    let grants = noon();
    let made = |length: usize| {
        let path = Below::new(&"a".repeat(length)).unwrap();
        let grant = grants.grant(&Granted::Read, &path, minute());
        grant.map(|(grant, _)| (grants.check(grant.expose(), "GET", &path), grant))
    };
    let (checked, grant) = made(6017).unwrap();
    assert_eq!(checked, Ok(Granted::Read));
    assert_eq!(grant.expose().len(), MOST_GRANT_BYTES);
    let error = made(6018).unwrap_err();
    assert_eq!(error.reason(), LinkErrorKind::Path);
    let long = "a".repeat(MOST_GRANT_BYTES + 1);
    assert_eq!(
        grants.check(&long, "GET", &path()),
        Err(GrantError::Malformed)
    );
}

#[test]
fn an_upload_takes_the_bytes_it_is_held_to_and_no_others() {
    let upload = Upload::new("text/plain", 5);
    assert_eq!(upload.takes(Some("Text/Plain"), b"hello"), Ok(()));
    let large = upload.takes(Some("text/plain"), b"hello!");
    assert_eq!(large, Err(UploadError::TooLarge));
    for sent_as in [None, Some(""), Some("text/html"), Some("text/plain; a=b")] {
        let refused = upload.takes(sent_as, b"hello");
        assert_eq!(refused, Err(UploadError::MediaType), "{sent_as:?}");
    }
    // One held to no media type at all takes nothing.
    let none = Upload::new("", 5).takes(None, b"");
    assert_eq!(none, Err(UploadError::MediaType));
    let held = upload.sha256(*Digest::of("hello").as_bytes());
    assert_eq!(held.takes(Some("text/plain"), b"hello"), Ok(()));
    let other = held.takes(Some("text/plain"), b"jello");
    assert_eq!(other, Err(UploadError::Checksum));
}

#[test]
fn a_link_is_the_route_s_url_the_path_and_its_grant() {
    let base = Base::new("https://app.example/files/", Plain::Refused).unwrap();
    let links = GrantedLinks::new(&base, noon());
    let path = Below::new("in/a b?%2e.png").unwrap();
    let link = links.read_link(&path, minute()).unwrap();
    assert_eq!(link.method(), LinkMethod::Get);
    assert_eq!(link.headers(), [] as [(&str, String); 0]);
    assert_eq!(link.expires(), 1_798_286_460);
    let (url, grant) = link.url().expose().split_once("?grant=").unwrap();
    assert_eq!(url, "https://app.example/files/in/a%20b%3F%252e.png");
    assert_eq!(links.grants().check(grant, "GET", &path), Ok(Granted::Read));

    let upload = Upload::new("Image/PNG", 5);
    let put = links.upload(&path, &upload, minute()).unwrap();
    let SignedUpload::Link(put) = put else {
        panic!("a route takes a PUT");
    };
    assert_eq!(put.method(), LinkMethod::Put);
    assert_eq!(put.headers(), [("Content-Type", "image/png".to_owned())]);
    let (_, grant) = put.url().expose().split_once("?grant=").unwrap();
    let granted = Granted::Write(Upload::new("image/png", 5));
    assert_eq!(links.grants().check(grant, "PUT", &path), Ok(granted));
    let shown = format!("{links:?} {link:?} {put:?}");
    assert!(!shown.contains(grant), "{shown}");
    assert_eq!(
        format!("{:?}", links.grants()),
        "Grants { route: \"files\", .. }"
    );
}

#[test]
fn each_refusal_has_its_name_and_its_sentence() {
    for (error, kind, said) in [
        (
            GrantError::Key,
            "bad_key",
            "a key that signs grants has at least 32 bytes",
        ),
        (GrantError::Malformed, "malformed", "the text is no grant"),
        (
            GrantError::Forged,
            "forged",
            "the grant is not signed with this key",
        ),
        (
            GrantError::Route,
            "other_route",
            "the grant is for another route",
        ),
        (GrantError::Expired, "expired", "the grant has expired"),
        (
            GrantError::Method,
            "other_method",
            "the grant is for another method",
        ),
        (
            GrantError::Path,
            "other_path",
            "the grant is for another file",
        ),
    ] {
        assert_eq!((error.kind(), error.to_string().as_str()), (kind, said));
        assert_eq!(
            lunarlight_said::Says::said(&error).id(),
            format!("files.grant.{kind}")
        );
    }
    for (error, kind, said) in [
        (
            UploadError::TooLarge,
            "too_large",
            "the upload is larger than it may be",
        ),
        (
            UploadError::MediaType,
            "other_media_type",
            "the upload was not sent as the media type it is held to",
        ),
        (
            UploadError::Checksum,
            "checksum",
            "the upload is not the bytes its checksum is of",
        ),
    ] {
        assert_eq!((error.kind(), error.to_string().as_str()), (kind, said));
        assert_eq!(
            lunarlight_said::Says::said(&error).id(),
            format!("files.upload.{kind}")
        );
    }
}

#[test]
fn an_upload_is_held_to_its_size_and_checksum_as_its_pieces_come() {
    let digest = Digest::of("hello");
    let upload = Upload::new("text/plain", 5).sha256(*digest.as_bytes());
    let refused = upload.receiving(Some("text/html")).unwrap_err();
    assert_eq!(refused, UploadError::MediaType);
    let receiving = || upload.receiving(Some("Text/Plain")).unwrap();
    let mut whole = receiving();
    for piece in ["he", "", "llo"] {
        assert_eq!(whole.take(piece.as_bytes()), Ok(()));
    }
    assert_eq!(whole.take(b"!"), Err(UploadError::TooLarge));
    assert_eq!(whole.ended(), Ok(()));
    let mut cut = receiving();
    assert_eq!(cut.take(b"hell"), Ok(()));
    assert_eq!(cut.ended(), Err(UploadError::Checksum));
    let any = Upload::new("text/plain", 5);
    assert_eq!(any.receiving(Some("text/plain")).unwrap().ended(), Ok(()));
}
