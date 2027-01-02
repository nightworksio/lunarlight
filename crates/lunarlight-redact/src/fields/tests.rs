use super::*;

/// A line that stands whole.
const WHOLE: Place = Place {
    starts: true,
    ends: true,
};

fn found(line: &str) -> Vec<&str> {
    let keys = Keys::none().named(&[
        "password",
        "api_key",
        "token",
        "cookie",
        "authorization",
        "proxy_authorization",
        "dek",
        "pwd",
    ]);
    Fields::new()
        .unwrap()
        .found(line.as_bytes(), &keys, None, WHOLE)
        .0
        .into_iter()
        .map(|found| &line[found.value])
        .collect()
}

#[test]
fn a_value_is_found_however_it_is_written() {
    for (line, values) in [
        // Joined.
        ("password=hunter2", vec!["hunter2"]),
        ("a=b&token=x%20y&password=z;w", vec!["x%20y", "z"]),
        ("https://h/p?token=abc#x \"", vec!["abc#x"]),
        (r"\npassword=a\b\nnext", vec![r"a\b"]),
        ("%26token=abc", vec!["abc"]),
        ("user[password]=abc", vec!["abc"]),
        // Quoted.
        (r#"password: "a \" b", x"#, vec![r#"a \" b"#]),
        ("password = 'a b'", vec!["a b"]),
        (r#"{"token":"a","password":"b"#, vec!["a", "b"]),
        (r#"{\"token\":\"a\\\"b\",\"x\":1}"#, vec![r#"a\\\"b"#]),
        (r#"{\\\"token\\\":\\\"a\\\",\\\"x\\\":1}"#, vec!["a"]),
        // Under a quoted key.
        (r#"{"token":12,"x":1}"#, vec!["12"]),
        (r#"{"token":null,"password":"null"}"#, vec!["null"]),
        (r#"{"token":nullx}"#, vec!["nullx"]),
        (r#"{"token":["a",["b"]],"x":1}"#, vec![r#"["a",["b"]]"#]),
        (r#"{"token":{"a":{"b":1}},"x":1}"#, vec![r#"{"a":{"b":1}}"#]),
        ("[password] => hunter2", vec!["hunter2"]),
        // Lists and objects, however deep, and cut short.
        (
            r#"{"token":{"a":[{"b":{"c":"}"}}]},"x":1}"#,
            vec![r#"{"a":[{"b":{"c":"}"}}]}"#],
        ),
        (r#"{"token":["a\"]","b"],"x":1}"#, vec![r#"["a\"]","b"]"#]),
        (r#"{"token":["a\\"],"x":["b"]}"#, vec![r#"["a\\"]"#]),
        (r#"{"token":{"a":{"b":1},"#, vec![r#"{"a":{"b":1},"#]),
        (
            r#""{\"token\":{\"a\":\"it's\\\"}\"},\"x\":1}""#,
            vec![r#"{\"a\":\"it's\\\"}\"}"#],
        ),
        (
            r#"{"body":"{\"token\":{\"a\":[1","x":"y"}"#,
            vec![r#"{\"a\":[1"#],
        ),
        // Only the quote of a quoted key says how many strings its JSON is in.
        (r#"\"token\" = ["a]", 1]"#, vec![r#"["a]", 1]"#]),
        // A list that does not close ends where the string around it does.
        (r#"{"msg":"{\"token\":[1,2"}"#, vec!["[1,2"]),
        (
            r#"{"body":"{\"msg\":\"{\\\"token\\\":[1,2\"}"}"#,
            vec!["[1,2"],
        ),
        ("token={'a': ['b c']} x", vec!["{'a': ['b c']}"]),
        ("password: {a: b, c: d} x", vec!["{a: b, c: d}"]),
        // A header, whatever its scheme.
        ("Authorization: Bearer abc then", vec!["Bearer abc"]),
        ("authorization: Token abc then", vec!["Token abc"]),
        ("Authorization: Whatever abc", vec!["Whatever abc"]),
        ("Authorization: Whatever a1 then", vec!["Whatever a1"]),
        ("Proxy-Authorization: My abc then", vec!["My abc"]),
        ("Authorization: abc", vec!["abc"]),
        (
            r#"Authorization: Digest username="a b", nonce=c, response="d" then"#,
            vec![r#"Digest username="a b", nonce=c, response="d""#],
        ),
        (
            r#"Authorization: Digest username="a", response="d e"#,
            vec![r#"Digest username="a", response="d e"#],
        ),
        (
            r#"-H "Authorization: ApiKey abc=" -H "Accept: x""#,
            vec!["ApiKey abc="],
        ),
        ("[Authorization] => Token abc", vec!["Token abc"]),
        ("AUTHORIZATION=Token abc", vec!["Token abc"]),
        ("authorization = Token abc", vec!["Token abc"]),
        ("?authorization=abc HTTP/1.1", vec!["abc"]),
        ("authorization=ok user=12", vec!["ok"]),
        ("password= abc==", vec!["abc=="]),
        ("password = a=b", vec!["a=b"]),
        // A key that is a word as well.
        ("dek=abc", vec!["abc"]),
        (r#"{"dek":"abc"}"#, vec!["abc"]),
        ("dek: \"0a1b2c3d4e5f6a7b\"", vec!["0a1b2c3d4e5f6a7b"]),
        ("dek: 0a1b2c3d4e5f6a7b", vec!["0a1b2c3d4e5f6a7b"]),
    ] {
        assert_eq!(found(line), values, "{line}");
    }
}

#[test]
fn a_value_is_found_after_a_colon_an_equals_sign_or_a_flag() {
    for (line, values) in [
        // After a colon.
        ("password: hunter2", vec!["hunter2"]),
        ("password: secret, user: me", vec!["secret"]),
        ("password: hunter2 for me", vec!["hunter2"]),
        ("password:secret for me", vec!["secret"]),
        ("api_key: secret for me", vec!["secret"]),
        ("apiKey: secret for me", vec!["secret"]),
        ("cookie: a=b; c=d=; e", vec!["a=b; c=d="]),
        // An assignment.
        ("password = hunter2", vec!["hunter2"]),
        ("token := abc", vec!["abc"]),
        // Where one value ends and the next begins.
        (r#"{"token":[password]:x"#, vec!["[password]", "x"]),
        ("Authorization: 1abc def", vec!["1abc"]),
        ("\\u0026token=abc", vec!["abc"]),
        (r"password=abc\d e", vec![r"abc\d"]),
        ("cookie: a=b c=d", vec!["a=b"]),
        ("cookie: a=b; =c", vec!["a=b"]),
        ("Authorization: Digest a=b c=d", vec!["Digest a=b"]),
        ("Authorization: Digest a=b, =c", vec!["Digest a=b"]),
        ("Authorization: Digest a=, b=c", vec!["Digest a="]),
        // After a flag.
        (
            "mysql --password=Xk3pQ9vL2mZ7wR4t -h db",
            vec!["Xk3pQ9vL2mZ7wR4t"],
        ),
        ("git -u admin:Xk3pQ9vL", vec!["admin:Xk3pQ9vL"]),
        // A tag that is empty starts no value.
        ("<password>Xk3pQ9vL2mZ7wR4t", vec!["Xk3pQ9vL2mZ7wR4t"]),
        // Joined, outside a query, where a quote and `;` are part of a setting.
        ("password=p@ss;word\"it's x", vec!["p@ss;word\"it's"]),
        ("password=a;b;token=c", vec!["a;b", "c"]),
        ("password=a; x", vec!["a"]),
        ("password=a;", vec!["a"]),
        (r#"{"m":"password=a;b","x":1}"#, vec!["a;b"]),
        ("echo 'api_key=a b' x", vec!["a b"]),
        // Under a key spelled as no word is, words up to the next setting.
        (
            "api_key=correct horse battery",
            vec!["correct horse battery"],
        ),
        ("api_key=a b token=c", vec!["a b", "c"]),
        ("api_key=a b&token=c", vec!["a b", "c"]),
        ("api_key=a b \t", vec!["a b"]),
        (r"api_key=a\b c", vec![r"a\b c"]),
        ("api_key=a b=", vec!["a b="]),
        ("?x=1&api_key=a b", vec!["a"]),
        ("?api_key=a b", vec!["a"]),
        ("api_key=a =b", vec!["a =b"]),
        ("api_key=a b==", vec!["a b=="]),
        ("api_key=a b= c", vec!["a b= c"]),
        ("--api_key=a b", vec!["a"]),
        // Behind an `=` written escaped.
        ("r=%2Fcb%3Ftoken%3Dabc%26x%3D1", vec!["abc"]),
        (r"\u0026token\u003Dabc\u0026x", vec!["abc"]),
        ("token%3da%3Db c", vec!["a%3Db"]),
        ("token%3Da%2", vec!["a%2"]),
        ("pwd%3Dabc", vec!["abc"]),
        // After a flag named for a key, the word, and a login of a command that has one.
        ("tool --password abcdef", vec!["abcdef"]),
        // One in the place of a value is the value, and takes its own.
        ("api_key: --password zq9xw", vec!["--password", "zq9xw"]),
        ("Use --password abc --host x", vec!["abc"]),
        ("The --password a1b2c3 is set", vec!["a1b2c3"]),
        ("tool --token,abc", vec!["abc"]),
        ("tool --password = abc", vec!["abc"]),
        ("wget --user me:hunter2 x", vec!["me:hunter2"]),
        ("curl -u me:hunter2", vec!["me:hunter2"]),
    ] {
        assert_eq!(found(line), values, "{line}");
    }
}

#[test]
fn what_is_no_value_is_left() {
    for line in [
        "token=",
        "tokens=512",
        "password= host=localhost",
        "token=&x=1",
        "password=\"\"",
        "password: reset it here",
        "password: you get one",
        "let token = token::new();",
        "if token == other",
        "let token = tokens.next().unwrap();",
        "let token = other;",
        "token = f(x1)",
        "api_key = read the manual",
        "password = $other",
        "token=$TOKEN",
        "token=${TOKEN}",
        "token={token}",
        "token=<your-token>",
        "password=***",
        "password: |",
        "token=None",
        "Token: expired",
        "Authorization: the board has to approve",
        "Authorization: not required",
        "authorization = await header();",
        "Het dek: geverfd",
        "Het dek: 2x geverfd",
        "Het dek: onderhoudswerkzaamheden",
        "x=1",
        "password :abc def",
        "mysql --password\"abc\" x",
        "<password/>Xk3pQ9vL2mZ7wR4t",
        r#"{"token":true,"password":false,"api_key":null}"#,
        "token%3D",
        "token%3D x",
        "x%3Dabc",
        "token%3",
        r"token\u003",
        "Use --password later",
        "The --password option",
        "tool --password or --token",
        "tool --token id=a,b=c",
        "wget -U agent:x y",
        "rsync -u a:b c:d",
        "wget -Uagent:x y",
        "pwd%3D/srv/app",
    ] {
        assert_eq!(found(line), Vec::<&str>::new(), "{line}");
    }
}

#[test]
fn a_number_after_a_quoted_key_is_written_between_its_quote() {
    let keys = Keys::none().named(&["pin"]);
    let quotes = |line: &str| -> Vec<String> {
        let fields = Fields::new().unwrap();
        let found = fields.found(line.as_bytes(), &keys, None, WHOLE).0;
        found
            .into_iter()
            .map(|found| found.quote.map_or("", |quote| &line[quote]).to_owned())
            .collect()
    };
    for (line, quote) in [
        (r#"{"pin":1}"#, vec!["\""]),
        (r#"{"pin":["a]",{"b":1}],"x":1}"#, vec!["\""]),
        (r#"{"pin":{"a":"}"}}"#, vec!["\""]),
        (r#"{"pin":[[1]"#, vec![""]),
        (r#"{"body":"{\"pin\":[1"}"#, vec![""]),
        (r#"{\"pin\": -0.5E-2}"#, vec![r#"\""#]),
        (r#"{\\\"pin\\\":1e3}"#, vec![r#"\\\""#]),
        (r#"{"'pin'":1234}"#, vec!["\""]),
        (r#"{'"pin"':1234}"#, vec!["'"]),
        (r#"{"'pin'":[1,2]}"#, vec!["\""]),
        (r#"{"pin\\":1}"#, vec!["\""]),
        (r#"{\"pin\\\\\":1}"#, vec![r#"\""#]),
        (r#"{\"'pin'\":[1,2]}"#, vec![r#"\""#]),
        ("['pin'] => 7", vec!["'"]),
        ("[pin] => 7", vec![""]),
        (r#"{"pin":"7"}"#, vec![""]),
        (r#"{"pin":07}"#, vec![""]),
        (r#"{"pin":1.}"#, vec![""]),
        (r#"{"pin":-}"#, vec![""]),
        ("pin: 7", vec![""]),
        ("pin=7", vec![""]),
        (r#""pin" = 7"#, vec![""]),
    ] {
        assert_eq!(quotes(line), quote, "{line}");
    }
}

#[test]
fn what_is_longer_than_a_look_is_a_value() {
    for length in [MOST_LOOK, MOST_LOOK + 1] {
        let dollar = format!("token=${}", "A".repeat(length - 1));
        let word = format!("password: {} more", "a".repeat(length));
        let values = |line: &str| found(line).len();
        let longer = usize::from(length > MOST_LOOK);
        assert_eq!(values(&dollar), longer, "{length}");
        assert_eq!(values(&word), longer, "{length}");
    }
}

/// What opens a value below its key, and how far from the margin the key is.
#[test]
fn the_header_of_a_block_opens_the_value_below_its_key() {
    let keys = Keys::none().named(&["token"]);
    let fields = Fields::new().unwrap();
    let opened = |line: &str, ends| {
        let place = Place { starts: true, ends };
        let openers = fields.found(line.as_bytes(), &keys, None, place).1;
        let header = openers.into_iter().find(|opener| opener.header);
        header.and_then(|opener| opener.indent)
    };
    let long = "a".repeat(MOST_LOOK * 2);
    for header in [
        "|",
        ">",
        "|-",
        ">+",
        "|2",
        "|2-",
        ">-9",
        "!!str |",
        "! |",
        "!a >-",
        "&a |",
        "&a !!str >-",
        "!!str &a\t|",
        "!<tag:yaml.org,2002:str> |",
        &format!("!{long} &{long} |"),
    ] {
        let line = format!("token: {header}");
        assert_eq!(opened(&line, true), Some(0), "{header}");
        // One that a marker follows is none, but where a comment does first.
        assert_eq!(opened(&line, false), None, "{header}");
        let commented = format!("  token: {header}{}# a |", " ".repeat(MOST_LOOK * 2));
        for ends in [true, false] {
            assert_eq!(opened(&commented, ends), Some(2), "{header}");
        }
    }
    for (line, indent) in [
        ("token:|", 0),
        ("token : |", 0),
        ("\"token\": |", 0),
        ("'token' : |", 0),
        ("- token: |", 2),
        ("- - \"token\": |", 4),
        ("? token: |", 2),
        (": token: |", 2),
    ] {
        assert_eq!(opened(line, true), Some(indent), "{line}");
    }
    for line in [
        "token: |x",
        "token: |#note",
        "token: | note",
        "token: |123",
        "token: a | b",
        "token: ||",
        "token: !a",
        "token: & |",
        "token: !a!b&c|",
        "token: !a !b |",
        "token: &a &b |",
        "token = |",
        "token=|",
        "a token: |",
        "{token: |",
        "? token",
        ": |",
    ] {
        assert_eq!(opened(line, true), None, "{line}");
    }
}

#[test]
fn a_header_is_at_the_margin_or_none() {
    let keys = Keys::none().named(&["token"]);
    let place = Place {
        starts: false,
        ends: true,
    };
    let (found, openers) = Fields::new()
        .unwrap()
        .found(b"token: |", &keys, None, place);
    assert_eq!(found.len(), 0);
    let indents: Vec<_> = openers.iter().map(|opener| opener.indent).collect();
    assert_eq!(indents, [None]);
}

/// The words that may be a password that looks like a tag or an anchor, and
/// where what they stand before starts.
#[test]
fn a_tag_and_an_anchor_stand_before_a_value() {
    let fields = Fields::new().unwrap();
    for (text, ends, words, at) in [
        ("!a b", true, vec!["a"], 3),
        ("&a\t b", true, vec!["a"], 4),
        ("!a &b c", true, vec!["a", "b"], 6),
        ("&a !b c", true, vec!["a", "b"], 6),
        ("!a !b c", true, vec!["a"], 3),
        ("&a &b c", true, vec!["a"], 3),
        ("!!str &b c", true, vec!["b"], 9),
        ("!!strs b", true, vec!["!strs"], 7),
        ("!<tag:a> b", true, vec![], 9),
        ("!<!a> b", true, vec![], 6),
        ("!<a> b", true, vec!["<a>"], 5),
        ("! b", true, vec![], 2),
        // Alone, or before a comment, one is a value, unless it is known.
        ("!a", true, vec![], 0),
        ("&a", true, vec![], 0),
        ("!a # b", true, vec![], 0),
        ("!!str", true, vec![], 5),
        ("!!str # b", true, vec![], 6),
        // A marker follows.
        ("!a ", false, vec!["a"], 3),
        ("!a", false, vec!["a"], 2),
        ("a !b", true, vec![], 0),
        // No tag ends in what ends a word between brackets, or a statement.
        ("!a, b", true, vec![], 0),
        ("&a; b", true, vec![], 0),
        ("!a) b", true, vec![], 0),
        ("!a] b", true, vec![], 0),
        ("!a &b} c", true, vec!["a"], 3),
        // One that ends as a key does is one of the two, but where it is a key.
        ("&a: b", true, vec!["a:"], 4),
        ("!a= b", true, vec!["a="], 4),
        ("!a &key: b", true, vec!["a"], 3),
        ("", true, vec![], 0),
    ] {
        let read = fields.properties(text.as_bytes(), ends, false, |end| {
            text[..end].ends_with("key:")
        });
        let found: Vec<_> = read.words.into_iter().map(|word| &text[word]).collect();
        assert_eq!((found, read.at), (words, at), "{text}");
        let stop = text.find("key:").map(|key| key + 4);
        assert_eq!(read.stop, stop, "{text}");
    }
}

/// What stands for the word of a here-document or a here-string: how its lines
/// end, where it has any, and whether it is left as one by custom.
#[test]
fn a_here_document_is_known_by_what_begins_it() {
    use opener::Ending::{Blanks, Exact, Php, Tabs};
    let (flag, joined, spaced, yaml) = (Form::Flag, Form::Joined, Form::Spaced, Form::Yaml);
    for (text, form, here) in [
        ("<<EOT", joined, Some(("EOT", Some(Exact), true))),
        ("<< end_KEY x", spaced, Some(("end_KEY", Some(Exact), true))),
        ("<<\\EOT;", joined, Some(("EOT", Some(Exact), true))),
        ("<<'EOT' x", flag, Some(("EOT", Some(Exact), true))),
        ("<<-EOT", joined, Some(("EOT", Some(Tabs), true))),
        ("<<-EOT", flag, Some(("EOT", Some(Tabs), true))),
        ("<<-EOT", spaced, Some(("EOT", Some(Blanks), true))),
        ("<<-EOT", yaml, Some(("EOT", Some(Blanks), true))),
        ("<<~EOT", joined, Some(("EOT", Some(Blanks), true))),
        ("$(cat <<-EOT", spaced, Some(("EOT", Some(Tabs), true))),
        ("\"$( cat <<EOT", joined, Some(("EOT", Some(Exact), true))),
        // A word that is none by custom may be a secret.
        ("<<hunter2", joined, Some(("hunter2", Some(Exact), false))),
        ("<<EOT1", joined, Some(("EOT1", Some(Exact), false))),
        ("<<EOT_", joined, Some(("EOT_", Some(Exact), false))),
        (
            "<<\"two words\" x",
            joined,
            Some(("two words", Some(Exact), false)),
        ),
        ("<<'EOT", joined, Some(("EOT", Some(Exact), false))),
        // PHP is written after a blank, and where a word by custom ends a line.
        ("<<<EOT \t", spaced, Some(("EOT", Some(Php), true))),
        ("<<<'EOT'", yaml, Some(("EOT", Some(Php), true))),
        ("<<<EOT", joined, Some(("EOT", Some(Php), true))),
        ("<<<EOT x", spaced, Some(("EOT", Some(Php), false))),
        ("<<<hunter2", spaced, Some(("hunter2", Some(Php), false))),
        ("<<<EOT x", joined, Some(("EOT", None, false))),
        ("<<<hunter2", joined, Some(("hunter2", None, false))),
        ("<<< \"a b\" c", flag, Some(("a b", None, false))),
        ("<<<EOT", flag, Some(("EOT", None, false))),
        ("$(cat <<<EOT)", spaced, Some(("EOT)", None, false))),
        // A here-string between quotes is a part of what they are around.
        ("\"$(cat <<<EOT)\"", joined, None),
        ("<<", joined, None),
        ("<EOT", joined, None),
        ("<<<<EOT", joined, None),
        ("a <<EOT", joined, None),
        ("$ <<EOT", joined, None),
        ("$(cat EOT", joined, None),
    ] {
        let line = text.as_bytes();
        let site = form.site(true, true, last_here(line));
        let found = here_in(line, 0, site).map(|here| (&text[here.word], here.ends, here.usual));
        assert_eq!(found, here, "{text}");
    }
}

#[test]
fn what_a_marker_follows_is_left_to_it() {
    for (text, word) in [
        ("<<EOT", Some(("EOT", false))),
        ("<<EOT ", Some(("EOT", true))),
        ("<<", Some(("", false))),
        ("<<<\"", Some(("", false))),
        ("$(", Some(("", false))),
        ("$", None),
    ] {
        let line = text.as_bytes();
        let site = Form::Joined.site(false, false, last_here(line));
        let found = here_in(line, 0, site).map(|here| (&text[here.word], here.usual));
        assert_eq!(found, word, "{text}");
    }
}

#[test]
fn the_last_here_document_of_a_line_is_found_before_a_string() {
    for (line, last) in [
        ("<<a <<b", Some(4)),
        ("<<a <<<b", Some(0)),
        ("<<<a <<<b", Some(5)),
        ("<a <<<<b <", None),
        ("", None),
    ] {
        assert_eq!(last_here(line.as_bytes()), last, "{line}");
    }
}

/// The command a here-document is given to goes, where it is more than a name.
#[test]
fn what_a_here_document_withholds() {
    let fields = Fields::new().unwrap();
    for (text, withheld) in [
        ("$(cat <<EOT", vec![]),
        ("$(a b <<EOT", vec!["a b"]),
        ("$(a b <<hunter2", vec!["a b", "hunter2"]),
        ("$(a1 <<<b", vec!["a1", "b"]),
        ("<<$TOKEN", vec!["$TOKEN"]),
        ("<<<$TOKEN", vec![]),
    ] {
        let line = text.as_bytes();
        let site = Form::Joined.site(false, true, last_here(line));
        let here = here_in(line, 0, site).unwrap();
        let parts = here.withheld(&fields, line).into_iter();
        assert_eq!(
            parts.map(|part| &text[part]).collect::<Vec<_>>(),
            withheld,
            "{text}"
        );
    }
}

#[test]
fn a_here_document_ends_at_its_word() {
    use opener::Ending::{Blanks, Exact, Php, Tabs};
    for (line, ending, end) in [
        ("EOT", Exact, Some(3)),
        ("\tEOT", Exact, None),
        ("EOT ", Exact, None),
        ("EOT;", Exact, None),
        ("\t\tEOT", Tabs, Some(5)),
        ("\t EOT", Tabs, None),
        ("\tEOT;", Tabs, None),
        ("\t EOT", Blanks, Some(5)),
        (" EOT;", Blanks, None),
        (" \tEOT;", Php, Some(5)),
        ("EOT, 1", Php, Some(3)),
        ("EOT", Php, Some(3)),
        ("EOTX", Php, None),
        ("EOT_", Php, None),
        ("EO", Exact, None),
    ] {
        let found = opener::here_end(line.as_bytes(), b"EOT", ending);
        assert_eq!(found, end, "{line:?} {ending:?}");
    }
}
