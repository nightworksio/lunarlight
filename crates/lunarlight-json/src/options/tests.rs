use super::*;

#[test]
fn the_default_is_a_mebibyte_128_deep_two_spaces_and_lf() {
    let options = Options::new();
    assert_eq!(options, Options::default());
    assert_eq!(
        options.limits,
        Limits::default().bytes(1024 * 1024).depth(128)
    );
    assert_eq!(
        Limits::default(),
        Limits::default().bytes(1_048_576).depth(128)
    );
    assert_eq!(options.indent, Indent::Spaces(2));
    assert_eq!(options.line_end, LineEnd::Lf);
}

#[test]
fn each_option_changes_its_own_and_keeps_the_rest() {
    let limits = Limits::default().bytes(1).depth(2);
    let options = Options::new().limits(limits);
    assert_eq!((limits.most_bytes(), limits.most_depth()), (1, 2));
    assert_eq!(options.limits, limits);
    assert_eq!(options.indent, Indent::default());
    let options = options.indent(Indent::Tab);
    assert_eq!((options.limits, options.indent), (limits, Indent::Tab));
    assert_eq!(options.line_end, LineEnd::Lf);
    let options = options.line_end(LineEnd::CrLf);
    assert_eq!(
        (options.limits, options.indent, options.line_end),
        (limits, Indent::Tab, LineEnd::CrLf)
    );
}

#[test]
fn an_indent_and_a_line_end_are_written_as_they_say() {
    assert_eq!(Indent::Spaces(4).text(), "    ");
    assert_eq!(Indent::Spaces(0).text(), "");
    assert_eq!(Indent::Tab.text(), "\t");
    assert_eq!(LineEnd::Lf.text(), "\n");
    assert_eq!(LineEnd::CrLf.text(), "\r\n");
}

#[test]
fn a_text_s_line_end_is_that_of_its_first_line() {
    assert_eq!(LineEnd::of("{\n}\r\n"), Some(LineEnd::Lf));
    assert_eq!(LineEnd::of("{\r\n}\n"), Some(LineEnd::CrLf));
    assert_eq!(LineEnd::of("{}"), None);
    // A lone `\r` is space, and the one before a `\n` is its line end's.
    assert_eq!(LineEnd::of("{\r}"), None);
    assert_eq!(LineEnd::of("{\r}\n"), Some(LineEnd::Lf));
    assert_eq!(LineEnd::of("{\r}\r\n"), Some(LineEnd::CrLf));
}

#[test]
fn limits_are_debugged_as_their_bytes_and_their_depth() {
    assert_eq!(
        format!("{:?}", Limits::default()),
        "Limits { bytes: 1048576, depth: 128 }"
    );
}
