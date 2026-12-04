use super::*;

fn found(line: &str) -> Vec<&str> {
    let keys = Keys::none().named(&["password", "api_key", "token", "cookie"]);
    Fields::new()
        .unwrap()
        .found(line.as_bytes(), &keys)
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
        "x=1",
    ] {
        assert_eq!(found(line), Vec::<&str>::new(), "{line}");
    }
}
