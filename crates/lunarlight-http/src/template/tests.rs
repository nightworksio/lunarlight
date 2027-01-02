use super::*;
use lunarlight_testkit::every_text;

fn template(text: &str) -> PathTemplate {
    PathTemplate::new(text).unwrap()
}

#[test]
fn a_template_names_its_parameters() {
    let path = template("/guilds/{guild_id}/members/{user_id}");
    assert_eq!(
        path.parameters().collect::<Vec<_>>(),
        ["guild_id", "user_id"]
    );
    assert_eq!(template("/").parameters().count(), 0);
    assert_eq!(
        template("/v1/{name}:cancel/{a}-{_b2}")
            .parameters()
            .collect::<Vec<_>>(),
        ["name", "a", "_b2"]
    );
}

#[test]
fn a_template_is_kept_as_written() {
    let path: PathTemplate = "/channels/{id}/messages".parse().unwrap();
    assert_eq!(path.as_str(), "/channels/{id}/messages");
    assert_eq!(path.to_string(), "/channels/{id}/messages");
    assert_eq!(
        format!("{path:?}"),
        "PathTemplate(\"/channels/{id}/messages\")"
    );
}

#[test]
fn a_malformed_template_is_refused_with_its_reason() {
    for (bad, kind) in [
        ("x", "relative"),
        ("", "relative"),
        ("/x y", "character"),
        ("/x?y=1", "character"),
        ("/x#y", "character"),
        ("/a\\b", "character"),
        ("/a\u{0}b", "character"),
        ("/a\u{7f}", "character"),
        ("/café", "character"),
        ("/a\"b", "character"),
        ("/a/%2e%2e/b", "character"),
        ("/a/.%2e", "character"),
        ("/100%", "character"),
        ("/a/../b", "dot_segment"),
        ("/..", "dot_segment"),
        ("/./a", "dot_segment"),
        ("/a/.", "dot_segment"),
        ("//a", "empty_segment"),
        ("/a//b", "empty_segment"),
        ("/{id", "unclosed"),
        ("/id}", "unopened"),
        ("/{a{b}}", "nested"),
        ("/{}", "name"),
        ("/{1d}", "name"),
        ("/{a-b}", "name"),
        ("/{é}", "name"),
        ("/{a}/{a}", "repeated"),
        ("/{a}-{a}", "repeated"),
        ("/{a}{b}", "adjacent"),
        ("/x{a}{b}y", "adjacent"),
        ("/{+a}/b", "rest"),
        ("/b{+a}", "rest"),
        ("/{+}", "name"),
    ] {
        let refused = PathTemplate::new(bad).unwrap_err();
        assert_eq!(refused.kind(), kind, "{bad:?}: {refused}");
        assert_ne!(refused.to_string(), "");
    }
    let longest = format!("/{}", "a".repeat(MOST_BYTES - 1));
    assert!(PathTemplate::new(&longest).is_ok());
    let longer = format!("{longest}a");
    assert_eq!(PathTemplate::new(&longer), Err(TemplateError::TooLong));
}

#[test]
fn a_template_takes_what_a_path_segment_holds_as_it_is() {
    for good in [
        "/",
        "/a",
        "/a/",
        "/.well-known/openid",
        "/a/...b",
        "/a/..b/c.",
        "/v1/{name}:cancel",
        "/a-._~!$&'()*+,;=:@/b",
        "/{_}",
    ] {
        assert!(PathTemplate::new(good).is_ok(), "{good}");
    }
}

#[test]
fn a_path_of_the_template_names_each_value() {
    let path = template("/guilds/{guild}/members/{user}");
    assert_eq!(
        path.matches("/guilds/1/members/a%20b"),
        Some(vec![("guild", "1"), ("user", "a%20b")])
    );
    for other in [
        "/guilds/1/members",
        "/guilds/1/members/2/x",
        "/guilds//members/2",
        "/guilds/1/member/2",
        "guilds/1/members/2",
        "/guilds/1/members/2?x=1",
        "/guilds/1/members/2#x",
        "/guilds/../members/2",
        "/guilds/%2E%2e/members/2",
        "/guilds/./members/2",
    ] {
        assert_eq!(path.matches(other), None, "{other}");
    }
    assert_eq!(template("/").matches("/"), Some(vec![]));
    assert_eq!(template("/").matches(""), None);
    assert_eq!(template("/a/").matches("/a/"), Some(vec![]));
    assert_eq!(template("/a/").matches("/a"), None);
    assert_eq!(
        template("/a/{id}").matches("/a/..x"),
        Some(vec![("id", "..x")])
    );
}

#[test]
fn a_parameter_within_a_segment_takes_as_little_as_the_rest_lets_it() {
    let cancel = template("/v1/{name}:cancel");
    assert_eq!(
        cancel.matches("/v1/op:1:cancel"),
        Some(vec![("name", "op:1")])
    );
    assert_eq!(cancel.matches("/v1/:cancel"), None);
    let two = template("/{a}-{b}");
    assert_eq!(two.matches("/x-y-z"), Some(vec![("a", "x"), ("b", "y-z")]));
    assert_eq!(two.matches("/-y"), None);
    assert_eq!(two.matches("/--y"), Some(vec![("a", "-"), ("b", "y")]));
    assert_eq!(two.matches("/x-"), None);
    let around = template("/a{x}b{y}c");
    assert_eq!(
        around.matches("/abbbcc"),
        Some(vec![("x", "b"), ("y", "bc")])
    );
    assert_eq!(around.matches("/abc"), None);
    assert_eq!(
        template("/{x}.json").matches("/ü.json"),
        Some(vec![("x", "ü")])
    );
}

/// Whether `part` reads as `texts` and parameters in turn, by trying every
/// split, each parameter taking the shortest that lets the rest match.
fn reference<'p>(texts: &[&str], part: &'p str) -> Option<Vec<&'p str>> {
    let (first, rest) = texts.split_first()?;
    let part = part.strip_prefix(first)?;
    if rest.is_empty() {
        return part.is_empty().then(Vec::new);
    }
    let ends = part
        .char_indices()
        .map(|(at, _)| at)
        .skip(1)
        .chain([part.len()]);
    ends.filter(|end| *end > 0).find_map(|end| {
        let mut values = reference(rest, &part[end..])?;
        values.insert(0, &part[..end]);
        Some(values)
    })
}

#[test]
fn every_short_segment_reads_as_trying_every_split_does() {
    let parts = every_text(&["a", "b", "-"], 6);
    for texts in [
        vec!["", ""],
        vec!["a", ""],
        vec!["", "a"],
        vec!["a", "a"],
        vec!["", "-", ""],
        vec!["a", "-", "b"],
        vec!["", "ab", "a", ""],
        vec!["-", "a", "a", "-"],
    ] {
        let written: String = texts
            .iter()
            .enumerate()
            .map(|(at, text)| match at {
                0 => (*text).to_owned(),
                _ => format!("{{p{at}}}{text}"),
            })
            .collect();
        let path = template(&format!("/{written}"));
        for part in &parts {
            let whole = format!("/{part}");
            let found: Option<Vec<&str>> = path
                .matches(&whole)
                .map(|values| values.into_iter().map(|(_, value)| value).collect());
            assert_eq!(found, reference(&texts, part), "{written:?} {part:?}");
        }
    }
}

#[test]
fn a_template_is_filled_with_encoded_values() {
    let path = template("/guilds/{guild}/members/{user}");
    assert_eq!(
        path.fill([("user", "a b/c?d%e"), ("guild", "1")]),
        Ok("/guilds/1/members/a%20b%2Fc%3Fd%25e".to_owned())
    );
    assert_eq!(
        template("/v1/{name}:cancel").fill(vec![("name".to_owned(), "é~")]),
        Ok("/v1/%C3%A9~:cancel".to_owned())
    );
    assert_eq!(
        template("/a/").fill(Vec::<(&str, &str)>::new()),
        Ok("/a/".to_owned())
    );
    let refused = |values: &[(&str, &str)]| path.fill(values.iter().copied()).unwrap_err();
    assert_eq!(
        refused(&[("guild", "1")]),
        FillError::Missing {
            name: "user".to_owned()
        }
    );
    assert_eq!(
        refused(&[("guild", "1"), ("user", "2"), ("role", "3")]),
        FillError::Unknown {
            name: "role".to_owned()
        }
    );
    assert_eq!(
        refused(&[("guild", "1"), ("guild", "2"), ("user", "3")]),
        FillError::Repeated {
            name: "guild".to_owned()
        }
    );
    assert_eq!(
        refused(&[("guild", ""), ("user", "3")]),
        FillError::Empty {
            name: "guild".to_owned()
        }
    );
    for dot in [".", ".."] {
        assert_eq!(
            refused(&[("guild", dot), ("user", "3")]),
            FillError::Dot {
                name: "guild".to_owned()
            }
        );
    }
    assert_eq!(
        template("/x/{a}.").fill([("a", ".")]).unwrap_err().kind(),
        "dot"
    );
    assert_eq!(
        template("/x/{a}.").fill([("a", "..")]),
        Ok("/x/...".to_owned())
    );
}

#[test]
fn a_filled_path_is_matched_back_to_its_encoded_values() {
    let path = template("/files/{dir}/{name}.{kind}");
    let filled = path
        .fill([("dir", "a/b"), ("name", "x.y"), ("kind", "tar gz")])
        .unwrap();
    assert_eq!(filled, "/files/a%2Fb/x.y.tar%20gz");
    assert_eq!(
        path.matches(&filled),
        Some(vec![
            ("dir", "a%2Fb"),
            ("name", "x"),
            ("kind", "y.tar%20gz")
        ])
    );
}

#[test]
fn a_template_that_ends_in_the_rest_of_a_path_names_it_and_takes_it() {
    let path = template("/files/{owner}/{+path}");
    assert_eq!(path.rest(), Some("path"));
    assert_eq!(template("/files/{owner}/{path}").rest(), None);
    assert_eq!(template("/files").rest(), None);
    let values = [("owner", "ada"), ("path", "a b/c%/d")];
    let filled = path.fill(values).unwrap();
    assert_eq!(filled, "/files/ada/a%20b/c%25/d");
    assert_eq!(
        path.matches(&filled),
        Some(vec![("owner", "ada"), ("path", "a%20b/c%25/d")])
    );
    let climbing = path.fill([("owner", "ada"), ("path", "a/./b")]);
    let refused = climbing.unwrap_err();
    assert_eq!((refused.kind(), refused.parameter()), ("dot", Some("path")));
}

#[test]
fn a_filled_template_stays_below_its_base() {
    let path = template("/notes/{id}");
    for base in ["https://api.example/v1", "https://api.example/v1/"] {
        assert_eq!(
            path.under(base, [("id", "../../admin")]),
            Ok("https://api.example/v1/notes/..%2F..%2Fadmin".to_owned())
        );
    }
    assert_eq!(
        path.under("https://api.example", [("id", "1")]),
        Ok("https://api.example/notes/1".to_owned())
    );
    for base in ["https://api.example/v1?key=1", "https://api.example/#x"] {
        assert_eq!(path.under(base, [("id", "1")]), Err(FillError::Base));
    }
    assert_eq!(
        path.under("https://api.example", [("id", "..")])
            .unwrap_err()
            .kind(),
        "dot"
    );
}

#[test]
fn a_value_is_encoded_as_text_within_its_segment() {
    assert_eq!(encode_segment("aZ09-._~"), "aZ09-._~");
    assert_eq!(
        encode_segment("/?#[]@!$&'()*+,;=%"),
        "%2F%3F%23%5B%5D%40%21%24%26%27%28%29%2A%2B%2C%3B%3D%25"
    );
    assert_eq!(encode_segment(" é\u{0}"), "%20%C3%A9%00");
    assert_eq!(encode_segment(""), "");
}

#[test]
fn a_value_is_a_whole_segment_unless_a_url_reads_it_as_none_or_as_climbing() {
    for value in ["a", "...", ".a", "a.", "%2e", " "] {
        assert!(is_segment_value(value), "{value:?}");
    }
    for value in ["", ".", ".."] {
        assert!(!is_segment_value(value), "{value:?}");
    }
}

#[test]
fn each_error_has_a_kind_and_says_what_is_wrong() {
    for (error, kind) in [
        (TemplateError::TooLong, "too_long"),
        (TemplateError::Relative, "relative"),
        (TemplateError::Character, "character"),
        (TemplateError::EmptySegment, "empty_segment"),
        (TemplateError::DotSegment, "dot_segment"),
        (TemplateError::Unclosed, "unclosed"),
        (TemplateError::Unopened, "unopened"),
        (TemplateError::Nested, "nested"),
        (TemplateError::Name, "name"),
        (TemplateError::Repeated, "repeated"),
        (TemplateError::Adjacent, "adjacent"),
        (TemplateError::Rest, "rest"),
    ] {
        assert_eq!(error.kind(), kind);
        assert_ne!(error.to_string(), "");
    }
    let name = || "id".to_owned();
    for (error, kind, said) in [
        (
            FillError::Missing { name: name() },
            "missing",
            "`id` has no value",
        ),
        (
            FillError::Unknown { name: name() },
            "unknown",
            "no parameter `id`",
        ),
        (
            FillError::Repeated { name: name() },
            "repeated",
            "`id` has two",
        ),
        (FillError::Empty { name: name() }, "empty", "`id` is empty"),
        (FillError::Dot { name: name() }, "dot", "`id` makes"),
        (FillError::Base, "base", "query or a fragment"),
    ] {
        assert_eq!(error.kind(), kind);
        assert!(error.to_string().contains(said), "{error}");
        let parameter = (kind != "base").then_some("id");
        assert_eq!(error.parameter(), parameter, "{error}");
    }
}
