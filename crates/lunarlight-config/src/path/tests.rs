use super::*;

fn steps(path: &str) -> Vec<String> {
    dotted(path).unwrap()
}

fn get_in(format: Format, text: &str, path: &str) -> Option<String> {
    let steps = steps(path);
    let path: Vec<&str> = steps.iter().map(String::as_str).collect();
    get(format, text, &path, &Limits::new()).unwrap()
}

fn set_in(format: Format, text: &str, path: &str, value: &str) -> Result<String, &'static str> {
    let steps = steps(path);
    let path: Vec<&str> = steps.iter().map(String::as_str).collect();
    set(format, text, &path, value, &Limits::new()).map_err(|error| error.kind())
}

#[test]
fn a_dotted_path_is_its_steps_with_dots_and_backslashes_escaped() {
    assert_eq!(steps("a.b.c"), ["a", "b", "c"]);
    assert_eq!(
        steps("app\\.kubernetes\\.io/name"),
        ["app.kubernetes.io/name"]
    );
    assert_eq!(steps("a\\\\b.c"), ["a\\b", "c"]);
    for path in ["", ".", "main.", ".apiKey", "main..apiKey", "a\\b", "a\\"] {
        assert_eq!(
            dotted(path).map_err(|error| error.kind()),
            Err("path"),
            "{path:?}"
        );
    }
}

#[test]
fn a_dotted_path_is_followed_through_each_format() {
    let yaml = "server:\n  port: 1\n  auth:\n    token: \"k3\"\nauth:\n  token: no\nlist: [a, b]\n";
    assert_eq!(
        get_in(Format::Yaml, yaml, "server.auth.token").as_deref(),
        Some("k3")
    );
    assert_eq!(
        get_in(Format::Yaml, yaml, "server.port").as_deref(),
        Some("1")
    );
    assert_eq!(get_in(Format::Yaml, yaml, "list.1").as_deref(), Some("b"));
    let ini = "; written by the service\nkey = outside\n[other]\nkey = no\n[server]\nkey = k4\n";
    assert_eq!(
        get_in(Format::Ini, ini, "server.key").as_deref(),
        Some("k4")
    );
    assert_eq!(get_in(Format::Ini, ini, "key").as_deref(), Some("outside"));
    let qt = "[Preferences]\nWebUI\\Port=8080\n";
    assert_eq!(
        get_in(Format::Ini, qt, "Preferences.WebUI.Port").as_deref(),
        Some("8080")
    );
    assert_eq!(get_in(Format::Dotenv, "A=1\n", "A").as_deref(), Some("1"));
}

#[test]
fn a_path_the_file_does_not_hold_is_none() {
    assert_eq!(
        get_in(
            Format::Yaml,
            "other:\n  auth:\n    apikey: k\n",
            "auth.apikey"
        ),
        None
    );
    assert_eq!(get_in(Format::Yaml, "a: [1]\n", "a.01"), None);
    assert_eq!(get_in(Format::Yaml, "a: [1]\n", "a.x"), None);
    assert_eq!(get_in(Format::Yaml, "a: 1\n", "a.b"), None);
    assert_eq!(get_in(Format::Yaml, "a: 1.5\nb: ~\nc: true\n", "a"), None);
    assert_eq!(get_in(Format::Yaml, "a: 1.5\nb: ~\nc: true\n", "b"), None);
    assert_eq!(
        get_in(Format::Yaml, "a: 1.5\nb: ~\nc: true\n", "c").as_deref(),
        Some("true")
    );
    assert_eq!(get_in(Format::Yaml, "# nothing\n", "a"), None);
    assert_eq!(
        get_in(Format::Ini, "[servers]\napi_key = k\n", "misc.api_key"),
        None
    );
    assert_eq!(get_in(Format::Dotenv, "A=1\n", "B"), None);
}

#[test]
fn a_path_the_format_has_no_place_for_is_refused() {
    let refused =
        |format, path: &[&str]| get(format, "", path, &Limits::new()).map_err(|error| error.kind());
    assert_eq!(refused(Format::Dotenv, &["A", "B"]), Err("path"));
    assert_eq!(refused(Format::Dotenv, &[]), Err("path"));
    assert_eq!(refused(Format::Ini, &[]), Err("path"));
    assert_eq!(refused(Format::Yaml, &["a", ""]), Err("path"));
    let refused =
        set(Format::Ini, "", &["", "a"], "v", &Limits::new()).map_err(|error| error.kind());
    assert_eq!(refused, Err("path"));
    let refused =
        set(Format::Dotenv, "", &["A", "B"], "v", &Limits::new()).map_err(|error| error.kind());
    assert_eq!(refused, Err("path"));
}

#[test]
fn a_file_its_reader_refuses_is_refused_by_the_reader_s_name() {
    let refused = get(Format::Yaml, "a: 1\na: 2\n", &["a"], &Limits::new()).unwrap_err();
    assert_eq!((refused.kind(), refused.line()), ("duplicate_key", Some(2)));
    let limits = Limits::new().lines(1);
    let refused = get(Format::Ini, "a=1\nb=2\n", &["a"], &limits).unwrap_err();
    assert_eq!(refused.kind(), "too_many_lines");
    let refused = get(Format::Dotenv, "a=1\nb=2\n", &["a"], &limits).unwrap_err();
    assert_eq!(refused.kind(), "too_many_lines");
}

#[test]
fn a_value_set_in_each_format_changes_its_own_bytes() {
    assert_eq!(
        set_in(Format::Dotenv, "# a\nA=1\n", "A", "2"),
        Ok("# a\nA=2\n".to_owned())
    );
    assert_eq!(
        set_in(
            Format::Ini,
            "[Preferences]\nWebUI\\Port=8080\n",
            "Preferences.WebUI.Port",
            "9090"
        ),
        Ok("[Preferences]\nWebUI\\Port=9090\n".to_owned())
    );
    assert_eq!(
        set_in(Format::Yaml, "s:\n  url: a # where\n", "s.url", "b"),
        Ok("s:\n  url: b # where\n".to_owned())
    );
    assert_eq!(
        set_in(Format::Yaml, "a: 1\n", "b.c", "x"),
        Ok("a: 1\nb:\n  c: x\n".to_owned())
    );
    assert_eq!(set_in(Format::Yaml, "a: {b: 1}\n", "a.c", "x"), Err("flow"));
    // A key longer than a YAML reader takes on its line is refused, about
    // the path.
    let long = "k".repeat(1025);
    let refused = set(
        Format::Yaml,
        "a: 1\n",
        &[long.as_str()],
        "x",
        &Limits::new(),
    )
    .unwrap_err();
    assert_eq!(
        (refused.kind(), refused.path().map(<[String]>::len)),
        ("long_key", Some(1))
    );
    assert_eq!(
        set_in(Format::Ini, "", "a", "x\ny"),
        Ok("a=x\\ny\n".to_owned())
    );
}

#[test]
fn a_yaml_value_keeps_its_kind_where_the_new_text_is_of_it() {
    assert_eq!(
        set_in(Format::Yaml, "port: 80\n", "port", "8080"),
        Ok("port: 8080\n".to_owned())
    );
    assert_eq!(
        set_in(Format::Yaml, "on: true\n", "on", "false"),
        Ok("on: false\n".to_owned())
    );
    assert_eq!(
        set_in(Format::Yaml, "port: 80\n", "port", "eighty"),
        Ok("port: eighty\n".to_owned())
    );
    assert_eq!(
        set_in(Format::Yaml, "name: x\n", "name", "8080"),
        Ok("name: '8080'\n".to_owned())
    );
    assert_eq!(
        set_in(Format::Yaml, "on: true\n", "on", "1"),
        Ok("on: '1'\n".to_owned())
    );
    assert_eq!(
        set_in(Format::Yaml, "a: 1\n", "b", "2"),
        Ok("a: 1\nb: '2'\n".to_owned())
    );
}

#[test]
fn a_toml_value_is_reached_and_set_by_its_path() {
    let toml = "[server]\nport = 0x50\nname = 'a'\non = true\nratio = 0.5\nlist = [1]\n\n[[vendor]]\nid = \"v\"\n";
    let got = |path: &str| get_in(Format::Toml, toml, path);
    assert_eq!(got("server.port").as_deref(), Some("80"));
    assert_eq!(got("server.name").as_deref(), Some("a"));
    assert_eq!(got("server.on").as_deref(), Some("true"));
    assert_eq!(got("vendor.0.id").as_deref(), Some("v"));
    for nothing in [
        "server.ratio",
        "server.list",
        "server",
        "vendor.1.id",
        "missing",
    ] {
        assert_eq!(got(nothing), None, "{nothing}");
    }
    // A value keeps its kind where the new text, read as TOML's bare
    // value, is of it, and is text otherwise.
    let set_toml = |text: &str, path: &str, value: &str| set_in(Format::Toml, text, path, value);
    assert_eq!(
        set_toml("port = 80\n", "port", "8_080"),
        Ok("port = 8080\n".to_owned())
    );
    assert_eq!(
        set_toml("on = true # x\n", "on", "false"),
        Ok("on = false # x\n".to_owned())
    );
    assert_eq!(
        set_toml("port = 80\n", "port", "eighty"),
        Ok("port = \"eighty\"\n".to_owned())
    );
    assert_eq!(
        set_toml("port = 80\n", "port", "true"),
        Ok("port = \"true\"\n".to_owned())
    );
    assert_eq!(
        set_toml("name = 'x'\n", "name", "8080"),
        Ok("name = '8080'\n".to_owned())
    );
    assert_eq!(
        set_toml("on = true\n", "on", "1"),
        Ok("on = \"1\"\n".to_owned())
    );
    assert_eq!(
        set_toml("a = 1\n", "b", "2"),
        Ok("a = 1\nb = \"2\"\n".to_owned())
    );
    assert_eq!(
        set_toml("a = 1\n", "s.t", "x"),
        Ok("a = 1\n\n[s]\nt = \"x\"\n".to_owned())
    );
    assert_eq!(set_toml("a = 1\n", "a.b", "x"), Err("mismatch"));
    assert_eq!(set_toml("a = \n", "a", "x"), Err("toml"));
    let refused = get(Format::Toml, "a = 1\na = 2\n", &["a"], &Limits::new()).unwrap_err();
    assert_eq!((refused.kind(), refused.line()), ("duplicate_key", Some(2)));
    assert_eq!(
        set(Format::Toml, "[t]\nx = 1\n", &["t"], "x", &Limits::new()),
        Ok("t = \"x\"\n".to_owned())
    );
    let refused = set(Format::Toml, "[[t]]\n", &["t", "0"], "x", &Limits::new()).unwrap_err();
    assert_eq!(
        (
            refused.kind(),
            refused.at(),
            refused.path().map(<[String]>::len)
        ),
        ("mismatch", Some(2), Some(2))
    );
    // TOML's empty key is a step like any other.
    let file = "\"\" = 1\n[t]\n\"\" = 'a'\n";
    let got = get(Format::Toml, file, &["t", ""], &Limits::new());
    assert_eq!(got.ok().flatten().as_deref(), Some("a"));
    let written = set(Format::Toml, "\"\" = 1\n", &[""], "2", &Limits::new());
    assert_eq!(written.ok().as_deref(), Some("\"\" = 2\n"));
}

#[test]
fn a_yaml_file_is_held_to_the_bytes_and_lines_before_it_is_read() {
    let kind = |text, limits| {
        get(Format::Yaml, text, &["a"], &limits).map_err(|error| (error.kind(), error.line()))
    };
    let text = "a: 1\nb: 2\n";
    assert_eq!(
        kind(text, Limits::new().bytes(10)),
        Ok(Some("1".to_owned()))
    );
    assert_eq!(
        kind(text, Limits::new().bytes(9)),
        Err(("too_large", Some(2)))
    );
    // A lone `\r` ends a YAML line, to the bound as to the reader.
    assert_eq!(
        kind("a: 1\rb: 2", Limits::new().lines(1)),
        Err(("too_many_lines", Some(2)))
    );
    assert!(kind("a: 1\rb: 2", Limits::new().lines(2)).is_ok());
    let put = |value, limits| {
        set(Format::Yaml, "a: x\n", &["a"], value, &limits).map_err(|error| error.kind())
    };
    assert_eq!(
        put("yyyy", Limits::new().bytes(8)),
        Ok("a: yyyy\n".to_owned())
    );
    assert_eq!(put("yyyyy", Limits::new().bytes(8)), Err("too_large"));
    assert_eq!(put("y", Limits::new().bytes(4)), Err("too_large"));
}
