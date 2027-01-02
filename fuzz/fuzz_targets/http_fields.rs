//! The readers of `lunarlight_http` that take a field or a part of a URL a
//! stranger wrote read any of them without stopping the process, within
//! their bounds, and what each one's writer writes reads back as it was.
//!
//! The first byte picks the reader and the second its choices; the rest is
//! what is read:
//!
//! - a `Set-Cookie` and a `Cookie`, each within its bytes, a cookie built
//!   again through the checked setters read back as itself, and a value
//!   never shown;
//! - a jar handed the cookie, which keeps one at most, changes nothing where
//!   it refuses, offers a cookie of the default path back to the URL that
//!   set it, and offers nothing to another site;
//! - a `Link`, read strictly, leniently and as written, each within its
//!   bounds and the three of one mind;
//! - a structured field as a list, a dictionary and an item, each written
//!   again and read as itself, and a refusal at a byte of the text;
//! - a `Range` and a `Content-Range`, written again and read as themselves,
//!   and a range answered by a whole of some length within that whole;
//! - a media type, strictly and leniently, written again and read as itself;
//! - a path template, kept as written, filled and matched again, and any
//!   path matched against it;
//! - a form's fields, written again as a form writes them and read as
//!   themselves;
//! - percent-encoding, each encoding decoded to the bytes it was made of;
//! - a URI reference split into its parts and joined again, resolved against
//!   a base, and read as a base, an origin, a login and an authority.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_encoding::percent::{self, Kept, decode, encode};
use lunarlight_http::base::{
    LED, bracketed, graphql_endpoint, has_login, host_and_port, led, origin_of, unbracketed,
    without_login,
};
use lunarlight_http::form::Limits;
use lunarlight_http::percent::decode_text;
use lunarlight_http::range::Answer;
use lunarlight_http::reference::{Parts, resolve, split};
use lunarlight_http::structured::{
    parse_dictionary, parse_item, parse_list, write_dictionary, write_list,
};
use lunarlight_http::{
    Base, ByteRanges, ContentRange, Form, FormKind, Jar, Link, LinkError, MediaReading, MediaType,
    PathTemplate, PercentKind, Plain, SameSite, Scope, SetCookie, TemplateError, cookie,
    cookie_header, cookies, encode_segment, is_token, link, media, template,
};
use lunarlight_testkit::StoppedClock;

/// How many readers the first byte picks among.
const READERS: u8 = 11;

/// The URLs a jar is handed a cookie for: either scheme, a port, a host
/// under another, and an address of each family.
const URLS: [&str; 5] = [
    "https://shop.example/account/orders",
    "http://shop.example:8080/",
    "https://a.b.shop.example/x/y/z",
    "http://127.0.0.1/a",
    "https://[::1]:8443/a/b",
];

/// A site no cookie of [`URLS`] belongs to.
const ELSEWHERE: &str = "https://elsewhere.example/";

/// Values a template is filled with: each would end its segment, climb out
/// of it or start an escape were it written as it is.
const VALUES: [&str; 8] = ["1", "a/b", "..", "%2e", "é x", "?q#f", ".", "x-y"];

/// The lengths of a whole a range is answered by.
const LENGTHS: [u64; 5] = [0, 1, 100, 1 << 40, u64::MAX];

fuzz_target!(|data: &[u8]| {
    let Some((&[reader, choice], rest)) = data.split_first_chunk::<2>() else {
        return;
    };
    // A form and an encoding are bytes; every other reader takes text.
    match reader % READERS {
        0 => form(rest),
        1 => percent(rest),
        reader => {
            let Ok(text) = std::str::from_utf8(rest) else {
                return;
            };
            match reader {
                2 => set_cookie(text),
                3 => jar(text, choice),
                4 => links(text),
                5 => structured(text),
                6 => ranges(text, choice),
                7 => media_type(text, choice),
                8 => path_template(text, choice),
                9 => references(text),
                _ => bases(text, choice),
            }
        }
    }
});

/// A `Set-Cookie` and a `Cookie`.
fn set_cookie(text: &str) {
    let pairs = cookies(text);
    assert!(pairs.is_empty() || text.len() <= cookie::MOST_HEADER_BYTES);
    for (name, _) in &pairs {
        assert!(!name.is_empty());
    }
    // A header is written only of names and values a server writes, and
    // then reads back as the pairs it was written of.
    if let Ok(written) = cookie_header(pairs.iter().map(|(name, value)| (name.as_str(), value))) {
        let written = written.expose();
        if written.len() <= cookie::MOST_HEADER_BYTES {
            assert_eq!(cookies(&written), pairs);
        }
    }

    let Some(read) = SetCookie::parse(text) else {
        return;
    };
    assert!(text.len() <= cookie::MOST_BYTES);
    // A control character that is no tab makes it no cookie, wherever it
    // stands, so a cookie read is written as one line.
    assert!(
        !text
            .bytes()
            .any(|byte| byte.is_ascii_control() && byte != b'\t')
    );
    assert!(!read.name().is_empty());
    assert!(
        read.max_age_seconds()
            .is_none_or(|seconds| seconds <= cookie::MOST_MAX_AGE)
    );
    if let Some(domain) = read.domain_named() {
        assert!(!domain.is_empty());
        assert_eq!(domain, domain.to_ascii_lowercase());
        // A reader takes a dot off and reads past a space or a tab, so a
        // domain that began with one would be written as another.
        assert!(!domain.starts_with(['.', ' ', '\t']), "{domain:?}");
    }
    assert!(read.path_named().is_none_or(|path| path.starts_with('/')));
    hidden(&read);

    // Whatever was read is written as a cookie that reads as itself: the
    // parts a reader reads past are not held, so none is written.
    let written = read.header().expose();
    assert!(!written.contains(['\r', '\n']));
    if written.len() <= cookie::MOST_BYTES {
        assert_eq!(SetCookie::parse(&written).as_ref(), Some(&read));
    }

    let Some(built) = rebuilt(&read) else {
        return;
    };
    assert_eq!(built, read);
    let written = built.header().expose();
    if written.len() <= cookie::MOST_BYTES {
        assert_eq!(SetCookie::parse(&written), Some(built));
    }
}

/// `read` built again through the setters that check what a server writes,
/// where they take its name, its value, its domain and its path.
fn rebuilt(read: &SetCookie) -> Option<SetCookie> {
    let mut built = SetCookie::new(read.name(), read.value().clone()).ok()?;
    if let Some(at) = read.expires_at() {
        built = built.expires(at);
    }
    if let Some(seconds) = read.max_age_seconds() {
        built = built.max_age(seconds);
    }
    if let Some(domain) = read.domain_named() {
        built = built.domain(domain).ok()?;
    }
    if let Some(path) = read.path_named() {
        built = built.path(path).ok()?;
    }
    if read.is_secure() {
        built = built.secure();
    }
    if read.is_http_only() {
        built = built.http_only();
    }
    if let Some(same_site) = read.same_site_named() {
        built = built.same_site(same_site);
    }
    Some(built)
}

/// A cookie printed for a developer does not show its value, where the
/// value is long enough to be told from the words around it and is of
/// letters and digits alone, which no other part of what is printed runs
/// to: its name, its domain and its path aside.
fn hidden(read: &SetCookie) {
    let value = read.value().expose();
    let told = value.len() >= 12 && value.bytes().all(|byte| byte.is_ascii_alphanumeric());
    let open = [
        read.name(),
        read.domain_named().unwrap_or_default(),
        read.path_named().unwrap_or_default(),
    ];
    if told && !open.iter().any(|part| part.contains(value.as_str())) {
        assert!(
            !format!("{read:?}").contains(value.as_str()),
            "a value is shown"
        );
    }
}

/// A jar handed the cookie `text` writes, as the answer of a URL of
/// [`URLS`].
fn jar(text: &str, choice: u8) {
    let Some(read) = SetCookie::parse(text) else {
        return;
    };
    let url = URLS[usize::from(choice / 2) % URLS.len()];
    let scope = if choice % 2 == 0 {
        Scope::Origin
    } else {
        Scope::Host
    };
    let jar = Jar::new(StoppedClock::default()).scope(scope);
    assert_eq!(jar.kept_by(), scope);
    match jar.set(url, &read) {
        Err(refused) => {
            let _ = refused.to_string();
            assert_eq!(refused.kind(), refused.reason().name());
            assert!(jar.is_empty(), "a cookie refused is not kept");
            assert!(jar.header(url).is_none());
        }
        Ok(()) => {
            assert!(jar.len() <= 1);
            // A `Max-Age` of 0 or an `Expires` gone by is taken and not
            // kept. One kept with no `Path` goes below the default path of
            // the URL that set it, which that URL is below.
            if jar.len() == 1 && read.path_named().is_none() {
                let offered = jar
                    .header(url)
                    .expect("a cookie goes back where it was set");
                let pair = format!("{}={}", read.name(), read.value().expose());
                assert_eq!(offered.expose().as_str(), pair);
            }
            if read.same_site_named() == Some(SameSite::None) {
                assert!(read.is_secure());
            }
        }
    }
    assert!(jar.header(ELSEWHERE).is_none(), "a cookie left its site");
    jar.clear();
    assert!(jar.is_empty());
}

/// A `Link`, by each of its three readings.
fn links(text: &str) {
    let strict = Link::parse(text);
    let lenient = Link::parse_lenient(text);
    let written = Link::parse_as_written(text);
    let long = text.len() > link::MOST_BYTES;
    assert_eq!(strict == Err(LinkError::TooLong), long);
    assert_eq!(lenient == Err(LinkError::TooLong), long);
    assert_eq!(written.as_ref().err() == Some(&LinkError::TooLong), long);
    for refused in [strict.as_ref().err(), lenient.as_ref().err()]
        .into_iter()
        .flatten()
    {
        let _ = refused.to_string();
        assert!(!refused.kind().is_empty());
    }
    for read in [&strict, &lenient].into_iter().flatten() {
        assert!(read.len() <= link::MOST_LINKS);
        for link in read {
            let target = link.target().expose();
            // A target is a URI reference, and ends at the first `>`.
            assert!(
                !target.contains(|c: char| c == '<'
                    || c == '>'
                    || c.is_whitespace()
                    || c.is_control())
            );
            assert!(text.contains(target.as_str()));
            let relations: Vec<&str> = link.relations().collect();
            parameters(link.parameters(), &relations, |relation| link.is(relation));
            for (name, value) in link.parameters() {
                let first = link.parameter(&name.to_ascii_uppercase());
                assert!(first.is_some());
                if link.parameters().filter(|(other, _)| other == name).count() == 1 {
                    assert_eq!(first, Some(value));
                }
            }
        }
    }
    // What a strict reading takes whole, a lenient one passes nothing over
    // in.
    if let Ok(strict) = &strict {
        assert_eq!(lenient.as_ref(), Ok(strict));
    }
    if let Ok(written) = &written {
        assert!(written.len() <= link::MOST_LINKS);
        for link in written {
            let target = link.target_unchecked().expose();
            assert!(!target.contains('>'));
            assert!(text.contains(target.as_str()));
            let relations: Vec<&str> = link.relations().collect();
            parameters(link.parameters(), &relations, |relation| link.is(relation));
        }
        // A link a lenient reading takes is one as it is written too.
        if let Ok(lenient) = &lenient {
            assert!(written.len() >= lenient.len());
        }
    }
}

/// The parameters and the relations of one link, within their bounds: each
/// name a token in lower case, and each relation one the link answers to in
/// any case.
fn parameters<'l, V: 'l>(
    parameters: impl ExactSizeIterator<Item = &'l (String, V)>,
    relations: &[&str],
    is: impl Fn(&str) -> bool,
) {
    assert!(parameters.len() <= link::MOST_PARAMETERS);
    for (name, _) in parameters {
        assert!(is_token(name), "{name:?}");
        assert_eq!(*name, name.to_ascii_lowercase());
    }
    for relation in relations {
        assert!(!relation.is_empty());
        assert!(!relation.contains(|c: char| c.is_ascii_whitespace()));
        assert!(is(&relation.to_ascii_uppercase()));
    }
}

/// A structured field, as each of the three things a field is.
fn structured(text: &str) {
    match parse_list(text) {
        Ok(list) => {
            let written = write_list(&list).expect("what was read is written");
            assert_eq!(parse_list(&written), Ok(list));
        }
        Err(refused) => within(refused.at(), text),
    }
    match parse_dictionary(text) {
        Ok(dictionary) => {
            for (at, (key, _)) in dictionary.iter().enumerate() {
                let first = dictionary.iter().position(|(other, _)| other == key);
                assert_eq!(first, Some(at), "a key is there twice");
            }
            let written = write_dictionary(&dictionary).expect("what was read is written");
            assert_eq!(parse_dictionary(&written), Ok(dictionary));
        }
        Err(refused) => within(refused.at(), text),
    }
    match parse_item(text) {
        Ok(item) => {
            let shown = format!("{item:?}");
            assert!(!shown.is_empty());
            let written = item.write().expect("what was read is written");
            assert_eq!(parse_item(&written), Ok(item));
        }
        Err(refused) => {
            let _ = refused.to_string();
            assert_eq!(refused.kind(), "malformed");
            within(refused.at(), text);
        }
    }
}

/// A refusal to read is at a byte of `text`, or at its end.
fn within(at: Option<usize>, text: &str) {
    let at = at.expect("a text that is not read is refused at a byte");
    assert!(at <= text.len(), "{at}");
}

/// A `Range` and a `Content-Range`.
fn ranges(text: &str, choice: u8) {
    let length = LENGTHS[usize::from(choice) % LENGTHS.len()];
    match ByteRanges::read(text) {
        Ok(read) => {
            let count = read.ranges().len();
            assert!((1..=lunarlight_http::range::MOST_RANGES).contains(&count));
            assert_eq!(ByteRanges::read(&read.to_string()).as_ref(), Ok(&read));
            for range in read.ranges() {
                if let (Some(first), Some(last)) = (range.first(), range.last()) {
                    assert!(first <= last);
                }
                if let Some(part) = range.within(length) {
                    assert!(part.first() <= part.last() && part.last() < length);
                }
            }
            let answer = read.answer(length);
            match answer {
                Answer::Whole => assert_eq!(answer.status(), 200),
                Answer::Part(named) => {
                    assert_eq!(answer.status(), 206);
                    let part = named.part().expect("a 206 names its part");
                    assert!(part.first() <= part.last() && part.last() < length);
                    assert_eq!(named.complete(), Some(length));
                }
                Answer::Unsatisfiable(named) => {
                    assert_eq!(answer.status(), 416);
                    assert_eq!((named.part(), named.complete()), (None, Some(length)));
                }
            }
            assert_eq!(answer.content_range().is_some(), answer.status() != 200);
        }
        Err(refused) => {
            let _ = refused.to_string();
            assert_eq!(refused.kind(), refused.reason().name());
            assert!(refused.at() <= text.len());
        }
    }
    match ContentRange::read(text) {
        Ok(read) => {
            assert_eq!(ContentRange::read(&read.to_string()), Ok(read));
            match (read.part(), read.complete()) {
                (Some(part), complete) => {
                    assert!(part.first() <= part.last());
                    assert!(complete.is_none_or(|complete| part.last() < complete));
                }
                (None, complete) => assert!(complete.is_some()),
            }
        }
        Err(refused) => assert!(refused.at() <= text.len()),
    }
}

/// A media type, read strictly or leniently.
fn media_type(text: &str, choice: u8) {
    let strict = MediaType::parse(text);
    let lenient = MediaType::read(text, MediaReading::Lenient);
    // What is written as RFC 9110 writes it is read the same either way.
    if strict.is_some() {
        assert_eq!(lenient, strict);
    }
    let read = if choice % 2 == 0 { strict } else { lenient };
    let Some(read) = read else {
        return;
    };
    assert!(text.len() <= media::MOST_BYTES);
    assert_eq!(
        read.essence(),
        format!("{}/{}", read.kind(), read.subtype())
    );
    for name in [read.kind(), read.subtype()] {
        assert!(is_token(name) && name.len() <= media::MOST_NAME_BYTES);
        assert_eq!(name, name.to_ascii_lowercase());
    }
    if let Some(suffix) = read.suffix() {
        assert!(!suffix.is_empty() && read.subtype().ends_with(suffix));
    }
    assert!(read.parameters().len() <= media::MOST_PARAMETERS);
    for (at, (name, _)) in read.parameters().enumerate() {
        assert!(is_token(name), "{name:?}");
        assert_eq!(*name, name.to_ascii_lowercase());
        let first = read
            .parameters()
            .find(|(other, _)| other == name)
            .map(|(_, value)| value.as_str());
        assert_eq!(read.parameter(&name.to_ascii_uppercase()), first, "{at}");
    }
    // Written, a value that is no token is quoted, which may take it past
    // the bytes that are read.
    let written = read.to_string();
    if written.len() <= media::MOST_BYTES {
        assert_eq!(MediaType::parse(&written), Some(read));
    }
}

/// A path template: the first line the template, the second a path.
fn path_template(text: &str, choice: u8) {
    let (written, path) = text.split_once('\n').unwrap_or((text, ""));
    let template = match PathTemplate::new(written) {
        Ok(template) => template,
        Err(refused) => {
            let _ = refused.to_string();
            assert!(!refused.kind().is_empty());
            if refused == TemplateError::TooLong {
                assert!(written.len() > template::MOST_BYTES);
            }
            return;
        }
    };
    assert!(written.len() <= template::MOST_BYTES && written.starts_with('/'));
    assert_eq!(template.as_str(), written);
    assert_eq!(template.to_string(), written);
    assert_eq!(written.parse::<PathTemplate>().as_ref(), Ok(&template));
    let names: Vec<&str> = template.parameters().collect();
    for (at, name) in names.iter().enumerate() {
        assert_eq!(names.iter().position(|other| other == name), Some(at));
        let rest = if template.rest() == Some(*name) {
            "+"
        } else {
            ""
        };
        assert!(written.contains(&format!("{{{rest}{name}}}")));
    }

    if let Some(values) = template.matches(path) {
        let matched: Vec<&str> = values.iter().map(|(name, _)| *name).collect();
        assert_eq!(matched, names);
        for (name, value) in values {
            let parted = value.contains('/');
            assert!(!value.is_empty() && (!parted || template.rest() == Some(name)));
            assert!(path.contains(value));
        }
    }

    // Each parameter is given a value of [`VALUES`], or the path where the
    // choice says so.
    let given: Vec<(&str, &str)> = names
        .iter()
        .enumerate()
        .map(|(at, name)| {
            let picked = usize::from(choice).wrapping_add(at) % (VALUES.len() + 1);
            (*name, VALUES.get(picked).copied().unwrap_or(path))
        })
        .collect();
    match template.fill(given.iter().copied()) {
        Ok(filled) => {
            assert!(filled.starts_with('/') && !filled.contains(['?', '#']));
            for (name, value) in &given {
                // The rest of a path keeps the `/`s between its segments.
                let rest = template.rest() == Some(*name);
                let mut pieces = value.split(|character| rest && character == '/');
                assert!(pieces.all(|piece| filled.contains(&encode_segment(piece))));
            }
            let read = template
                .matches(&filled)
                .expect("a path it names is its own");
            assert_eq!(read.len(), names.len());
            let under = template.under("https://api.example/v1/", given.iter().copied());
            assert_eq!(under, Ok(format!("https://api.example/v1{filled}")));
        }
        Err(refused) => {
            let _ = refused.to_string();
            assert!(!refused.kind().is_empty());
            let named = refused
                .parameter()
                .expect("a value is its parameter's fault");
            assert!(names.contains(&named));
        }
    }
}

/// A form's fields, within small bounds so the fuzzer reaches them.
fn form(written: &[u8]) {
    let limits = Limits::new().bytes(4096).fields(64);
    let read = match Form::read(written, limits) {
        Ok(read) => read,
        Err(refused) => {
            let _ = refused.to_string();
            assert_eq!(refused.kind(), refused.reason().name());
            assert_eq!(
                refused.reason() == FormKind::TooLong,
                written.len() > limits.most_bytes()
            );
            return;
        }
    };
    assert!(written.len() <= limits.most_bytes());
    let fields: Vec<_> = read.fields().collect();
    assert!(fields.len() <= limits.most_fields());
    for (name, _) in &fields {
        let named = read.all(name).count();
        assert!(named >= 1);
        assert_eq!(read.get(name).is_err(), named > 1);
    }
    match read.repeated() {
        Some(name) => assert!(read.all(name).count() > 1),
        None => assert!(fields.iter().all(|(name, _)| read.get(name).is_ok())),
    }

    // Written again as a form writes each name and value, it reads as the
    // fields it was.
    let again: Vec<String> = fields
        .iter()
        .map(|(name, value)| {
            let value = percent::form(value.expose().as_bytes());
            format!("{}={value}", percent::form(name.as_bytes()))
        })
        .collect();
    let again = again.join("&");
    let roomy = Limits::new().bytes(again.len()).fields(fields.len());
    assert_eq!(Form::read(again.as_bytes(), roomy), Ok(read));
}

/// Percent-encoding, by each set and each decoder.
fn percent(bytes: &[u8]) {
    for kept in [Kept::UNRESERVED, Kept::FORM] {
        let written = encode(bytes, kept);
        assert!(written.is_ascii());
        assert_eq!(decode(&written), bytes);
    }
    // A set that keeps `%` leaves an escape as it is, so what it writes
    // reads back as what the bytes themselves read as.
    let kept = Kept::UNRESERVED.with(b"%/");
    let written = encode(bytes, kept);
    assert!(written.is_ascii());
    assert_eq!(decode(&written), decode(bytes));

    let Ok(text) = std::str::from_utf8(bytes) else {
        return;
    };
    assert_eq!(
        decode_text(&encode(bytes, Kept::UNRESERVED)).as_deref(),
        Ok(text)
    );
    match decode_text(text) {
        Ok(read) => assert_eq!(read.as_bytes(), decode(text)),
        Err(refused) => {
            let _ = refused.to_string();
            assert_eq!(refused.kind(), refused.reason().name());
            assert!(refused.at() < text.len());
            if refused.reason() == PercentKind::Escape {
                assert_eq!(text.as_bytes().get(refused.at()), Some(&b'%'));
            }
        }
    }
}

/// A URI reference: the first line a base, the second a reference.
fn references(text: &str) {
    for line in text.lines() {
        assert_eq!(joined(&split(line)), line);
    }
    assert_eq!(joined(&split(text)), text);
    let shown = format!("{:?}", split(text));
    assert!(!shown.is_empty());

    let (base, reference) = text.split_once('\n').unwrap_or((text, ""));
    let resolved = resolve(base, reference);
    // A base is one with a scheme, and what is resolved against it has one.
    assert_eq!(resolved.is_some(), split(base).scheme.is_some());
    if let Some(resolved) = resolved {
        assert!(split(&resolved).scheme.is_some());
    }
}

/// The parts of a reference written one after the other with their
/// delimiters.
fn joined(parts: &Parts<'_>) -> String {
    let mut text = String::new();
    if let Some(scheme) = parts.scheme {
        text.push_str(scheme);
        text.push(':');
    }
    if let Some(authority) = parts.authority {
        text.push_str("//");
        text.push_str(authority);
    }
    text.push_str(parts.path);
    if let Some(query) = parts.query {
        text.push('?');
        text.push_str(query);
    }
    if let Some(fragment) = parts.fragment {
        text.push('#');
        text.push_str(fragment);
    }
    text
}

/// A text read as a base, an endpoint, an origin, a login and an authority.
fn bases(text: &str, choice: u8) {
    let plain = [Plain::Refused, Plain::Loopback, Plain::Allowed][usize::from(choice) % 3];
    let origin = origin_of(text);
    if let Some(origin) = &origin {
        assert!(origin.starts_with("http://") || origin.starts_with("https://"));
        assert_eq!(*origin, origin.to_ascii_lowercase());
        // An origin is written one way, so it is its own.
        assert_eq!(origin_of(origin).as_ref(), Some(origin));
    }
    for (read, endpoint) in [
        (Base::new(text, plain), false),
        (Base::endpoint(text, plain), true),
    ] {
        match read {
            Ok(base) => {
                assert_eq!(base.as_str(), text);
                assert_eq!(Some(base.origin()), origin);
                assert!(!has_login(text), "a base has a login");
                let parts = split(text);
                assert_eq!(base.path(), parts.path);
                assert!(parts.fragment.is_none());
                assert_eq!(base.query(), parts.query);
                assert!(endpoint || base.query().is_none());
                assert_eq!(base.is_plain(), text.starts_with("http://"));
                assert!(plain != Plain::Refused || !base.is_plain());
                assert!(graphql_endpoint(base.as_str(), "v4").ends_with("/graphql"));
            }
            Err(refused) => {
                let _ = refused.to_string();
                assert_eq!(refused.kind(), refused.reason().kind());
            }
        }
    }

    if let Some(without) = without_login(text) {
        assert!(!has_login(&without), "a login is left in");
        if !has_login(text) {
            assert_eq!(without, text);
        }
    }
    assert_eq!(led(text, LED).expose().as_str(), text);

    match host_and_port(text) {
        Ok((host, _)) => {
            assert!(!host.is_empty() && text.starts_with(host));
            assert_eq!(unbracketed(host), bracketed(host).unwrap_or(host));
        }
        Err(refused) => {
            let _ = refused.to_string();
            assert!(!refused.kind().is_empty());
        }
    }
}
