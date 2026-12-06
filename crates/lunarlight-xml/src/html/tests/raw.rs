use super::*;

#[test]
fn a_script_is_one_run_of_text_up_to_its_end_tag() {
    assert_eq!(
        steps("<script>if (a<b && c>d) { x = '</div>'; }</script><p>"),
        [
            "<<script>",
            "tif (a<b && c>d) { x = '</div>'; }",
            "></script>",
            "<<p>",
            ">@53",
            "eof"
        ]
    );
    assert_eq!(
        steps("<SCRIPT>a</script >"),
        ["<<SCRIPT>", "ta", "></script >", "eof"]
    );
    assert_eq!(
        steps("<script>a</SCRIPT/>"),
        ["<<script>", "ta", "></SCRIPT/>", "eof"]
    );
    assert_eq!(
        steps("<script>a</scripty>b</script>"),
        ["<<script>", "ta</scripty>b", "></script>", "eof"]
    );
    assert_eq!(
        steps("<script>a</script"),
        ["<<script>", "ta</script", ">@17", "eof"]
    );
    assert_eq!(
        steps("<script></script>"),
        ["<<script>", "></script>", "eof"]
    );
    assert_eq!(steps("<script>abc"), ["<<script>", "tabc", ">@11", "eof"]);
}

#[test]
fn a_script_end_tag_in_a_comment_after_a_script_tag_does_not_end_it() {
    for (text, held) in [
        (
            "<script><!--<script>x</script>y--></script>",
            "<!--<script>x</script>y-->",
        ),
        ("<script><!--x</script>", "<!--x"),
        ("<script><!-- <script> --></script>", "<!-- <script> -->"),
        ("<script><!-->x</script>", "<!-->x"),
        ("<script><!--->x</script>", "<!--->x"),
        (
            "<script><!-- <script> -- > </script> --></script>",
            "<!-- <script> -- > </script> -->",
        ),
        ("<script><!-- <scripts> </script>", "<!-- <scripts> "),
        (
            "<script><!-- <SCRIPT/> </script> </script>",
            "<!-- <SCRIPT/> </script> ",
        ),
    ] {
        let events = events(text);
        let Event::Text(run) = &events[1] else {
            panic!("{text}: a text")
        };
        assert_eq!(run.raw(), held, "{text}");
        assert!(matches!(events[2], Event::End(_)), "{text}");
    }
    let unended = "<script><!-- <script> </script>";
    assert_eq!(
        steps(unended),
        ["<<script>", "t<!-- <script> </script>", ">@31", "eof"]
    );
}

#[test]
fn raw_text_is_read_as_it_is_written() {
    for name in ["style", "xmp", "iframe", "noembed", "noframes", "noscript"] {
        let text = format!("<{name}>p > a {{ content: '&amp;' }}<b></{name}>");
        assert_eq!(
            steps(&text),
            [
                &format!("<<{name}>"),
                "tp > a { content: '&amp;' }<b>",
                &format!("></{name}>"),
                "eof"
            ],
            "{name}"
        );
    }
    assert_eq!(
        steps("<style>a\r\nb\rc</style>"),
        ["<<style>", "ta\nb\nc", "></style>", "eof"]
    );
    let events = events("<style>a&amp;\r\n</style>");
    let Event::Text(run) = &events[1] else {
        panic!("a text")
    };
    assert_eq!(
        run.chars().collect::<Vec<_>>(),
        [
            (7..8, 'a'),
            (8..9, '&'),
            (9..10, 'a'),
            (10..11, 'm'),
            (11..12, 'p'),
            (12..13, ';'),
            (13..15, '\n')
        ]
    );
}

#[test]
fn a_title_or_textarea_has_its_references_read_and_no_markup() {
    for name in ["title", "textarea", "TITLE"] {
        let text = format!("<{name}>A &amp; B <b>x</b></{name}>");
        assert_eq!(
            steps(&text),
            [
                &format!("<<{name}>"),
                "tA & B <b>x</b>",
                &format!("></{name}>"),
                "eof"
            ],
            "{name}"
        );
    }
}

#[test]
fn plaintext_runs_to_the_end_of_the_document() {
    assert_eq!(
        steps("<plaintext>a</plaintext><p>"),
        ["<<plaintext>", "ta</plaintext><p>", ">@27", "eof"]
    );
    assert_eq!(steps("<plaintext>"), ["<<plaintext>", ">@11", "eof"]);
}
