use super::*;

#[test]
fn commas_semicolons_backslashes_and_line_breaks_are_escaped() {
    assert_eq!(
        escaped("Kerkstraat 1; Utrecht, NL\\x\nboven"),
        "Kerkstraat 1\\; Utrecht\\, NL\\\\x\\nboven"
    );
    assert_eq!(escaped(""), "");
    assert_eq!(escaped("a:b"), "a:b");
}

#[test]
fn every_line_break_is_one_escaped_break_and_none_is_lost() {
    assert_eq!(escaped("a\r\nb\rc\nd"), "a\\nb\\nc\\nd");
    assert_eq!(escaped("a\n\nb"), "a\\n\\nb");
    assert_eq!(escaped("a\r\r\nb"), "a\\n\\nb");
    assert_eq!(escaped("end\n"), "end\\n");
}

#[test]
fn every_other_control_character_but_the_tab_is_left_out() {
    assert_eq!(escaped("a\u{0}b\u{7}c\td\u{1b}e\u{7f}f"), "abc\tdef");
    assert_eq!(escaped("\u{85}\u{2028}"), "\u{85}\u{2028}");
}

#[test]
fn a_text_reads_back_as_it_was_written_but_its_line_breaks() {
    for text in ["a;b,c\\d", "\\n is not a break", "é, ü; \\", ""] {
        assert_eq!(unescaped(&escaped(text)), text);
    }
    assert_eq!(unescaped(&escaped("a\r\nb")), "a\nb");
}

#[test]
fn an_escaped_colon_is_a_colon_and_any_other_escape_is_kept_as_it_is_written() {
    assert_eq!(unescaped("a\\:b\\tc\\"), "a:b\\tc\\");
    assert_eq!(unescaped("\\N\\n"), "\n\n");
    assert_eq!(unescaped("\\\\n"), "\\n");
}

#[test]
fn a_list_is_cut_at_each_comma_no_backslash_escapes() {
    assert_eq!(
        unescaped_list("a,b\\,c,,d\\\\,e"),
        ["a", "b,c", "", "d\\", "e"]
    );
    assert_eq!(unescaped_list(""), [""]);
    assert_eq!(unescaped_list("é,ü"), ["é", "ü"]);
}

#[test]
fn a_parameter_value_is_written_as_rfc_6868_writes_it_and_quoted_where_it_must_be() {
    assert_eq!(param_written("Jane Doe"), "Jane Doe");
    assert_eq!(param_written("Doe, Jane"), "\"Doe, Jane\"");
    assert_eq!(param_written("a;b"), "\"a;b\"");
    assert_eq!(param_written("mailto:x"), "\"mailto:x\"");
    assert_eq!(param_written("say \"hi\"^2\r\nbye"), "say ^'hi^'^^2^nbye");
    assert_eq!(param_written("a\u{7}b\tc"), "ab\tc");
}

#[test]
fn a_parameter_value_reads_back_as_it_was_written() {
    for value in ["say \"hi\"^2", "a\nb", "^", "plain"] {
        let written = param_written(value);
        assert_eq!(param_read(&written), value);
    }
    assert_eq!(param_read("^x^"), "^x^");
    assert_eq!(param_read("^N"), "^N");
}
