//! What the vectors cannot hold: how a comment is shown, cut and placed,
//! and the edges of each reader's comments.

use super::*;
use crate::{DeclarationKind, Lines};

/// A comment as a test compares it: its kind, its text, what the source
/// writes at its place, and the declaration it is in.
type Seen<'source> = (&'static str, String, &'source str, Option<usize>);

/// Each comment of `facts`, as a test compares it.
fn found<'source>(facts: &Facts, source: &'source str) -> Vec<Seen<'source>> {
    let each = |comment: &Comment| {
        let written = comment.at.text(source).unwrap_or_default();
        (
            comment.kind.name(),
            comment.text.clone(),
            written,
            comment.within,
        )
    };
    facts.comments.iter().map(each).collect()
}

/// A comment as a test expects it.
fn seen(
    kind: &'static str,
    text: &str,
    written: &'static str,
    within: Option<usize>,
) -> Seen<'static> {
    (kind, text.to_owned(), written, within)
}

/// The declaration that holds each of `comments` in `source`, where the
/// declarations are written as `declared`, in order. The comments are kept
/// backwards, so that they are put in order too.
fn placed(source: &str, declared: &[&str], comments: &[&str]) -> Vec<Option<usize>> {
    let lines = Lines::new(source);
    let mut facts = Facts::default();
    let at = |written: &str| {
        let start = source.find(written).unwrap();
        lines.locate(start..start.saturating_add(written.len()))
    };
    for written in declared {
        facts.declare(DeclarationKind::Function, None, at(written), None);
    }
    for written in comments.iter().rev() {
        facts.comment(CommentKind::Block, written, ("/*", "*/"), at(written));
    }
    facts.place_comments();
    facts
        .comments
        .iter()
        .map(|comment| comment.within)
        .collect()
}

#[test]
fn a_comment_shows_how_long_it_is_and_not_what_it_says() {
    let source = "/* password: hunter2 */";
    let mut facts = Facts::default();
    let at = Lines::new(source).locate(0..source.len());
    facts.comment(CommentKind::Block, source, ("/*", "*/"), at);
    let shown = format!("{:?}", facts.comments);
    assert!(!shown.contains("hunter2"), "{shown}");
    assert!(shown.contains("19 bytes"), "{shown}");
    assert!(shown.contains("Block"), "{shown}");
    assert!(shown.contains("within: None"), "{shown}");
}

#[test]
fn each_kind_has_its_name() {
    let kinds = [
        CommentKind::Line,
        CommentKind::Block,
        CommentKind::Doc,
        CommentKind::Markup,
    ];
    assert_eq!(
        kinds.map(CommentKind::name),
        ["line", "block", "doc", "markup"]
    );
}

#[test]
fn the_text_is_what_is_between_the_marks() {
    let mut facts = Facts::default();
    for (written, marks) in [
        ("// a\r", ("//", "")),
        ("// b", ("//", "")),
        ("<!-->", ("<!--", "-->")),
        ("<!--->", ("<!--", "-->")),
        ("<!---->", ("<!--", "-->")),
        ("/* c", ("/*", "*/")),
        ("/*", ("/*", "*/")),
        ("/* d */", ("/*", "*/")),
    ] {
        let at = Lines::new(written).locate(0..written.len());
        facts.comment(CommentKind::Block, written, marks, at);
    }
    let texts: Vec<_> = facts
        .comments
        .iter()
        .map(|comment| comment.text.as_str())
        .collect();
    assert_eq!(texts, [" a", " b", "", "", "", " c", "", " d "]);
    let ends: Vec<_> = facts
        .comments
        .iter()
        .map(|comment| comment.at.end)
        .collect();
    assert_eq!(ends, [4, 4, 5, 6, 7, 4, 2, 7]);
}

#[test]
fn a_comment_is_in_the_innermost_declaration_that_holds_it() {
    let source = "/*a*/ f{ /*b*/ g{ /*c*/ } /*d*/ h{} } /*e*/ i{/*f*/}";
    let declared = [
        "f{ /*b*/ g{ /*c*/ } /*d*/ h{} }",
        "g{ /*c*/ }",
        "h{}",
        "i{/*f*/}",
    ];
    let comments = ["/*a*/", "/*b*/", "/*c*/", "/*d*/", "/*e*/", "/*f*/"];
    let within = placed(source, &declared, &comments);
    assert_eq!(within, [None, Some(0), Some(1), Some(0), None, Some(3)]);
}

#[test]
fn a_comment_at_the_edge_of_a_declaration_is_in_it() {
    let source = "/*a*/f{}/*b*/";
    let within = placed(source, &[source], &["/*a*/", "/*b*/"]);
    assert_eq!(within, [Some(0), Some(0)]);
    let within = placed("f{}/*b*/", &["f{}"], &["/*b*/"]);
    assert_eq!(within, [None]);
}

#[cfg(feature = "php")]
#[test]
fn php_has_its_comments_from_its_tokens() {
    let source =
        "<?php\n// a\r\n# b\n/* c */\n/** d */\n$x = 1;\nfunction e() { /**/ /*** f */ }\n# g ?>\n";
    let facts = crate::php::read(source);
    assert_eq!(
        found(&facts, source),
        [
            seen("line", " a", "// a", None),
            seen("line", " b", "# b", None),
            seen("block", " c ", "/* c */", None),
            seen("doc", " d ", "/** d */", None),
            seen("block", "", "/**/", Some(0)),
            seen("doc", "* f ", "/*** f */", Some(0)),
            seen("line", " g ", "# g ", None),
        ]
    );
}

#[cfg(feature = "php")]
#[test]
fn a_comment_that_documents_a_declaration_is_kept() {
    let source = "<?php\n/** a */\nfunction b() {}\nclass C { /** d */ public function e() {} }\n";
    let facts = crate::php::read(source);
    let texts: Vec<_> = facts
        .comments
        .iter()
        .map(|comment| comment.text.as_str())
        .collect();
    assert_eq!(texts, [" a ", " d "]);
    let kinds: Vec<_> = facts.comments.iter().map(|comment| comment.kind).collect();
    assert_eq!(kinds, [CommentKind::Doc, CommentKind::Doc]);
}

#[cfg(feature = "script")]
#[test]
fn a_script_has_line_block_and_doc_comments() {
    use crate::script::{Dialect, read};
    let source = "// a\n/* b */\n/** c */\n/**/\nfunction d() { /*** e */ }\nconst f = 1; // g";
    let facts = read(source, Dialect::TypeScript);
    assert_eq!(
        found(&facts, source),
        [
            seen("line", " a", "// a", None),
            seen("block", " b ", "/* b */", None),
            seen("doc", " c ", "/** c */", None),
            seen("block", "", "/**/", None),
            seen("block", "** e ", "/*** e */", Some(0)),
            seen("line", " g", "// g", None),
        ]
    );
}

#[cfg(feature = "script")]
#[test]
fn each_comment_of_the_parser_is_one_of_ours() {
    use oxc_ast::ast::CommentKind as Parsed;
    let kinds = [
        (Parsed::Line, "// a"),
        (Parsed::HtmlOpen, "<!-- a"),
        (Parsed::HtmlClose, "--> a"),
        (Parsed::SingleLineBlock, "/** a */"),
        (Parsed::MultiLineBlock, "/*** a\n*/"),
        (Parsed::SingleLineBlock, "/**/"),
        (Parsed::SingleLineBlock, "/*! a */"),
    ];
    let kept = kinds.map(|(kind, whole)| crate::script::kept(kind, whole));
    assert_eq!(
        kept,
        [
            (CommentKind::Line, ("//", "")),
            (CommentKind::Line, ("<!--", "")),
            (CommentKind::Line, ("-->", "")),
            (CommentKind::Doc, ("/**", "*/")),
            (CommentKind::Block, ("/*", "*/")),
            (CommentKind::Block, ("/*", "*/")),
            (CommentKind::Block, ("/*", "*/")),
        ]
    );
}

#[cfg(feature = "script")]
#[test]
fn the_comments_of_a_script_read_in_parts_are_kept() {
    use crate::script::{Dialect, read};
    let source = "function a() { /* b */ }\nconst = ;\nfunction c() { /* d */ }\n";
    let facts = read(source, Dialect::JavaScript);
    let texts: Vec<_> = facts
        .comments
        .iter()
        .map(|comment| comment.text.as_str())
        .collect();
    assert_eq!(texts, [" b ", " d "]);
    assert_ne!(facts.errors, []);
}

#[cfg(feature = "script")]
#[test]
fn a_vue_template_keeps_the_comments_of_its_markup_and_its_expressions() {
    use crate::script::{Dialect, read};
    let source = "<!-- a -->\n<template>\n  <p :title=\"b(/* c */)\">{{ d // e\n }}</p>\n  <!-- f\n</template>\n";
    let facts = read(source, Dialect::Vue);
    assert_eq!(
        found(&facts, source),
        [
            seen("markup", " a ", "<!-- a -->", None),
            seen("block", " c ", "/* c */", None),
            seen("line", " e", "// e", None),
            seen("markup", " f\n</template>\n", "<!-- f\n</template>\n", None),
        ]
    );
}

#[cfg(feature = "script")]
#[test]
fn an_expression_with_a_slash_and_no_comment_has_none() {
    use crate::script::{Dialect, read};
    let source = "<template><p>{{ a / b }}</p></template>";
    assert_eq!(read(source, Dialect::Vue).comments, []);
}

#[cfg(feature = "rust")]
#[test]
fn rust_comments_are_in_the_item_they_document() {
    let source = "//! a\n/// b\n#[c]\nfn d() { // e\r\n    /* f /* g */ */\n}\n/** h */\nstruct I;";
    let facts = crate::rust::read(source);
    assert_eq!(
        found(&facts, source),
        [
            seen("doc", " a", "//! a", None),
            seen("doc", " b", "/// b", Some(0)),
            seen("line", " e", "// e", Some(0)),
            seen("block", " f /* g */ ", "/* f /* g */ */", Some(0)),
            seen("doc", " h ", "/** h */", Some(1)),
        ]
    );
}

#[cfg(feature = "blade")]
#[test]
fn a_template_keeps_its_comments_where_it_has_them() {
    let source = "é{{-- a --}}<p>{{ b() /* c */ }}</p>\n@php // d\n@endphp {{-- e";
    let facts = crate::blade::read(source);
    assert_eq!(
        found(&facts, source),
        [
            seen("markup", " a ", "{{-- a --}}", None),
            seen("block", " c ", "/* c */", None),
            seen("line", " d", "// d", None),
        ]
    );
    let first = facts.comments.first().unwrap();
    assert_eq!((first.at.position.line, first.at.position.column), (1, 2));
}
