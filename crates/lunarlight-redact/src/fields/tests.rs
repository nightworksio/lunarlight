use super::*;

fn found(line: &str) -> Vec<&str> {
    let keys = Keys::none().named(&[
        "password",
        "api_key",
        "token",
        "cookie",
        "authorization",
        "proxy_authorization",
        "dek",
    ]);
    Fields::new()
        .unwrap()
        .found(line.as_bytes(), &keys)
        .0
        .into_iter()
        .map(|(_, range)| &line[range])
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
        (r#"{"token":null}"#, vec!["null"]),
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
    ] {
        assert_eq!(found(line), Vec::<&str>::new(), "{line}");
    }
}
