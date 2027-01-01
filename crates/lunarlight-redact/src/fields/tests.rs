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
        "pwd",
    ]);
    Fields::new()
        .unwrap()
        .found(line.as_bytes(), &keys, None)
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
        let found = fields.found(line.as_bytes(), &keys, None).0;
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
    for length in [LOOK, LOOK + 1] {
        let dollar = format!("token=${}", "A".repeat(length - 1));
        let word = format!("password: {} more", "a".repeat(length));
        let values = |line: &str| found(line).len();
        let longer = usize::from(length > LOOK);
        assert_eq!(values(&dollar), longer, "{length}");
        assert_eq!(values(&word), longer, "{length}");
    }
}

#[test]
fn a_value_below_its_key_takes_so_many_lines_and_no_more() {
    let mut below = Some(Below {
        key: 0,
        indent: 0,
        taken: 0,
    });
    for _ in 0..MOST_BELOW {
        below = below.and_then(Below::took);
        assert!(below.is_some());
    }
    assert_eq!(below.and_then(Below::took), None);
}
