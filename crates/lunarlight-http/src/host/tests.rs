use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeSet, HashSet};

use lunarlight_idna::host::{MOST_BYTES, MOST_LABEL_BYTES};

use super::*;

fn name(text: &str) -> HostName {
    HostName::new(text).unwrap()
}

fn refused(text: &str) -> (Fault, usize) {
    let error = HostName::new(text).unwrap_err();
    (error.reason(), error.at())
}

fn hashed(name: &HostName) -> u64 {
    let mut state = DefaultHasher::new();
    name.hash(&mut state);
    state.finish()
}

/// Every attempt to carry a directive, a placeholder or a block of another
/// program's configuration through a name, each of which a name refuses
/// before anything is written with it.
const INJECTIONS: [&str; 16] = [
    "",
    "a b",
    "a\nb",
    "a\r\nb",
    "a\tb",
    "a}\n:80 {\n\tfile_server",
    "a { admin localhost:2019 }",
    "{$DOMAIN}",
    "{env.HOME}",
    "home.{$DOMAIN:home.local}",
    "import /etc/passwd",
    "# a comment",
    "a\"b",
    "a'b",
    "a;b",
    "a\u{0}b",
];

#[test]
fn a_name_of_letters_digits_and_hyphens_is_kept_as_written() {
    for written in [
        "a",
        "localhost",
        "door",
        "watch.home.example",
        "API.Example",
        "a-b.c-d",
        "1a.example",
        "a.1b",
        "3com.example",
        "xn--bcher-kva.example",
        "XN--BCHER-KVA.EXAMPLE",
        "a--b.example",
        "a.0xg",
        "a.x0",
        "0x1.a",
        "1.2.3.a",
    ] {
        let host = name(written);
        assert_eq!(host.as_str(), written);
        assert_eq!(host.to_string(), written);
        assert_eq!(host.as_ref(), written);
        assert!(!host.is_rooted(), "{written}");
        assert_eq!(written.parse::<HostName>(), Ok(host));
    }
}

#[test]
fn every_injection_is_refused_before_it_is_used() {
    for injection in INJECTIONS {
        assert!(HostName::new(injection).is_err(), "{injection:?}");
    }
}

#[test]
fn what_is_not_a_name_is_refused_with_its_kind_and_place() {
    for (text, fault, at) in [
        ("", Fault::Empty, 0),
        (".", Fault::Empty, 0),
        (".lead", Fault::EmptyLabel, 0),
        ("a..b", Fault::EmptyLabel, 2),
        ("trail..", Fault::EmptyLabel, 6),
        ("-a", Fault::Hyphen, 0),
        ("a-", Fault::Hyphen, 1),
        ("ok.-a.b", Fault::Hyphen, 3),
        ("ok.a-.b", Fault::Hyphen, 4),
        ("-", Fault::Hyphen, 0),
        ("*", Fault::Character, 0),
        ("a.*.b", Fault::Character, 2),
        ("**.a", Fault::Character, 0),
        ("1.2.3.4:80", Fault::Character, 7),
        ("door:80", Fault::Character, 4),
        ("door/x", Fault::Character, 4),
        ("[::1]", Fault::Character, 0),
        ("::1", Fault::Character, 0),
        ("a_b.example", Fault::Character, 1),
        ("bücher.example", Fault::Character, 1),
        ("a b", Fault::Character, 1),
        ("a\u{0}b", Fault::Character, 1),
        ("1.2.3.4", Fault::Numeric, 6),
        ("256.0.0.1", Fault::Numeric, 8),
        ("10.1", Fault::Numeric, 3),
        ("10.1.", Fault::Numeric, 3),
        ("123", Fault::Numeric, 0),
        ("api.0x7f", Fault::Numeric, 4),
        ("api.0X7F", Fault::Numeric, 4),
        ("api.0x", Fault::Numeric, 4),
        ("0xc0.88.99.10", Fault::Numeric, 11),
    ] {
        assert_eq!(refused(text), (fault, at), "{text:?}");
    }
}

/// The first fault from the left is the one named.
#[test]
fn the_first_fault_from_the_left_is_named() {
    assert_eq!(refused("-a.b_c"), (Fault::Hyphen, 0));
    assert_eq!(refused("a_.b-"), (Fault::Character, 1));
    assert_eq!(refused("a-.b_"), (Fault::Hyphen, 1));
    assert_eq!(refused("a..1"), (Fault::EmptyLabel, 2));
    assert_eq!(refused("a.b_.1"), (Fault::Character, 3));
}

#[test]
fn a_label_is_at_most_63_bytes() {
    let longest = "a".repeat(MOST_LABEL_BYTES);
    assert_eq!(name(&longest).as_str(), longest);
    assert_eq!(
        name(&format!("x.{longest}.y")).labels().nth(1),
        Some(&*longest)
    );

    let longer = "a".repeat(MOST_LABEL_BYTES + 1);
    assert_eq!(refused(&longer), (Fault::LabelTooLong, 63));
    assert_eq!(refused(&format!("x.{longer}")), (Fault::LabelTooLong, 65));
    // Past the bound, what the byte is does not matter.
    assert_eq!(refused(&format!("{longest}_")), (Fault::LabelTooLong, 63));
    assert_eq!(refused(&format!("{longest}-")), (Fault::LabelTooLong, 63));
}

#[test]
fn a_name_is_at_most_253_bytes_without_its_root() {
    // 63 + 1 + 63 + 1 + 63 + 1 + 61 = 253.
    let label = "a".repeat(MOST_LABEL_BYTES);
    let longest = format!("{label}.{label}.{label}.{}", "a".repeat(61));
    assert_eq!(longest.len(), MOST_BYTES);
    assert!(HostName::new(&longest).is_ok());
    let rooted = format!("{longest}.");
    assert!(name(&rooted).is_rooted());

    assert_eq!(refused(&format!("{longest}a")), (Fault::TooLong, 253));
    assert_eq!(refused(&format!("{longest}a.")), (Fault::TooLong, 253));
    // A name of 128 one-byte labels, 255 bytes in all.
    assert_eq!(
        refused(&format!("{}.a", "a.".repeat(127))),
        (Fault::TooLong, 253)
    );
    // The length is read first, whatever else is wrong.
    assert_eq!(refused(&"_".repeat(300)), (Fault::TooLong, 253));
}

#[test]
fn one_dot_at_the_end_is_the_root_and_two_are_an_empty_label() {
    let rooted = name("api.example.");
    assert!(rooted.is_rooted());
    assert_eq!(rooted.as_str(), "api.example.");
    assert_eq!(rooted.labels().collect::<Vec<_>>(), ["api", "example"]);
    assert_eq!(rooted.folded(), "api.example");
    assert_eq!(rooted, name("api.example"));
    assert!(name("localhost.").is_rooted());
    assert_eq!(refused("api.example.."), (Fault::EmptyLabel, 12));
}

#[test]
fn case_is_folded_to_compare_and_kept_to_print() {
    let shouted = name("API.Example.");
    let quiet = name("api.example");
    assert_eq!(shouted, quiet);
    assert_eq!(shouted.cmp(&quiet), Ordering::Equal);
    assert_eq!(shouted.partial_cmp(&quiet), Some(Ordering::Equal));
    assert_eq!(hashed(&shouted), hashed(&quiet));
    assert_eq!(shouted.to_string(), "API.Example.");
    assert_eq!(format!("{shouted:?}"), "HostName(\"API.Example.\")");
    assert_eq!(shouted.folded(), "api.example");
    assert_eq!(shouted.labels().collect::<Vec<_>>(), ["API", "Example"]);

    assert_ne!(name("api.example"), name("api.example.com"));
    assert_ne!(name("a.b"), name("ab"));
    let set: HashSet<HostName> = ["A.b", "a.B.", "a.c"].map(name).into_iter().collect();
    assert_eq!(set.len(), 2);
}

#[test]
fn names_sort_by_their_folded_form() {
    let sorted: BTreeSet<HostName> = ["b", "A", "a.", "B.a", "_"]
        .into_iter()
        .filter_map(|text| HostName::new(text).ok())
        .collect();
    let folded: Vec<String> = sorted.iter().map(HostName::folded).collect();
    assert_eq!(folded, ["a", "b", "b.a"]);
    assert_eq!(name("a").cmp(&name("B")), Ordering::Less);
    assert_eq!(name("B").cmp(&name("a")), Ordering::Greater);
    assert_eq!(name("ab").cmp(&name("A")), Ordering::Greater);
    // A name is not hashed as the start of a longer one.
    assert_ne!(hashed(&name("a")), hashed(&name("ab")));
}

#[test]
fn an_error_says_its_kind_and_place_and_never_the_text() {
    for (fault, kind, said) in [
        (Fault::Empty, "empty", "is empty"),
        (Fault::TooLong, "too_long", "is longer than a name is"),
        (Fault::EmptyLabel, "empty_label", "has an empty label"),
        (
            Fault::LabelTooLong,
            "label_too_long",
            "has a label longer than a label is",
        ),
        (
            Fault::Character,
            "character",
            "holds a character other than a letter, digit, hyphen or dot",
        ),
        (
            Fault::Hyphen,
            "hyphen",
            "has a label that begins or ends with a hyphen",
        ),
        (
            Fault::Numeric,
            "numeric",
            "ends in a number, which is read as an address",
        ),
    ] {
        let error = HostNameError::new(fault, 7);
        assert_eq!(fault.kind(), kind);
        assert_eq!(fault.to_string(), format!("the host name {said}"));
        assert_eq!(error.kind(), kind);
        assert_eq!(error.reason(), fault);
        assert_eq!(error.at(), 7);
        assert_eq!(
            error.to_string(),
            format!("the host name {said}, at byte 7")
        );
        assert_eq!(
            lunarlight_said::Says::said(&error).json(),
            format!(
                r#"{{"id":"said.joined.at_byte","arguments":{{"what":{{"id":"idna.host.{kind}","arguments":{{}}}},"at":7}}}}"#
            )
        );
    }

    let error = HostName::new("https://ana:word@api.example").unwrap_err();
    assert_eq!(error.kind(), "character");
    assert!(!error.to_string().contains("word"));
    assert!(!format!("{error:?}").contains("word"));
}

#[test]
fn a_special_use_name_is_one_of_the_registry_or_internal_or_under_one() {
    for (name, special) in [
        ("localhost", Some("localhost")),
        ("LOCALHOST.", Some("localhost")),
        ("api.example", Some("example")),
        ("api.Example.COM", Some("example.com")),
        ("example.com", Some("example.com")),
        ("printer.local", Some("local")),
        ("router.home.arpa", Some("home.arpa")),
        ("1.0.0.10.in-addr.arpa", Some("10.in-addr.arpa")),
        ("db.internal", Some("internal")),
        ("internal", Some("internal")),
        ("a_b.test", Some("test")),
        ("x.onion", Some("onion")),
        ("x.alt", Some("alt")),
        ("x.eap-noob.arpa", Some("eap-noob.arpa")),
        ("myexample", None),
        ("example.co", None),
        ("example.com.evil", None),
        ("in-addr.arpa", None),
        ("11.in-addr.arpa", None),
        ("arpa", None),
        ("printer.lan", None),
        ("", None),
        (".", None),
        ("..", None),
        ("example..", Some("example")),
        ("localhost...", Some("localhost")),
        ("printer.local..", Some("local")),
        ("..example", Some("example")),
    ] {
        assert_eq!(special_use(name), special, "{name:?}");
    }
}

#[test]
fn a_customary_name_is_asked_for_apart() {
    for (name, customary_name) in [
        ("printer.lan", Some("lan")),
        ("LAN", Some("lan")),
        ("box.localdomain.", Some("localdomain")),
        ("plan", None),
        ("lan.example", None),
        ("localhost", None),
    ] {
        assert_eq!(customary(name), customary_name, "{name:?}");
    }
    assert_eq!(special_use("printer.lan"), None);
}

#[test]
fn a_host_name_answers_for_itself() {
    let name = HostName::new("API.Example.").unwrap();
    assert_eq!(name.special_use(), Some("example"));
    assert_eq!(name.customary(), None);
    let name = HostName::new("nas.lan").unwrap();
    assert_eq!((name.special_use(), name.customary()), (None, Some("lan")));
    assert_eq!(HostName::new("api.acme.dev").unwrap().special_use(), None);
}

#[test]
fn every_set_of_the_list_is_read() {
    let sets: Vec<&str> = SPECIAL_USE
        .lines()
        .filter_map(|line| line.split_once(' ').map(|(set, _)| set))
        .collect();
    assert_eq!(
        sets,
        [
            "special-use-domain-names",
            "registry",
            "private",
            "customary"
        ]
    );
    assert!(SPECIAL_USE.lines().nth(1).unwrap().split(' ').count() > 40);
}

#[test]
fn a_host_is_read_without_the_one_dot_of_its_root() {
    assert_eq!(unrooted("example.com."), "example.com");
    assert_eq!(unrooted("example.com"), "example.com");
    assert_eq!(unrooted("example.com.."), "example.com.");
    assert_eq!(unrooted("."), "");
}
