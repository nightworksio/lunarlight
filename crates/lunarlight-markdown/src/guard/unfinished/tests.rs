use super::*;
use crate::chat::{Escape, Links, Profile};
use crate::{Options, parse};

fn refused(text: &str, options: &Options) -> Option<(Kind, usize)> {
    let refused = parse(text, options).err()?;
    Some((refused.reason(), refused.at()))
}

#[test]
fn a_value_that_ends_in_a_reference_with_no_end_is_refused() {
    let mdx = Options::new().mdx();
    for (text, at) in [
        ("<X a=\"&b\"/>\n", 6),
        ("<X a='&b'/>\n", 6),
        ("c <X a=\"?b=1&amp\">d</X>\n", 12),
        ("<X a=\"&#12\"/>\n", 6),
        ("<X a=\"&#x3\"/>\n", 6),
        ("<X a = \"&b\"/>\n", 8),
        ("> <X a=\n> \"&b\"/>\n", 11),
        ("<X a='b' c=\"d'&e\"/>\n", 14),
        ("`<X a=\"&b\"/>`\n", 7),
        // The title is looked for by a parse that reads no tag in text.
        ("[a](b \"c \nd\")\n\n<X a=\"&b\"/>\n", 21),
    ] {
        assert_eq!(
            refused(text, &mdx),
            Some((Kind::Unfinished, at)),
            "{text:?}"
        );
        assert_eq!(
            refused(text, &mdx.gfm()).map(|(kind, _)| kind),
            Some(Kind::Unfinished)
        );
    }
    for text in [
        "<X a=\"&b;\"/>\n",
        "<X a=\"?b=1&c=2\"/>\n",
        "<X a=\"b &\"/>\n",
        "<X a=\"&#\"/>\n",
        "<X a=\"#b\"/>\n",
        "<X a={\"&b\"}/>\n",
        "c \"R&D\" and 'R&D'\n",
        "<X a=\"b\"/> \"R&D\"\n",
    ] {
        assert_eq!(refused(text, &mdx), None, "{text:?}");
    }
    // Without MDX there is no tag whose value is read.
    assert_eq!(refused("<X a=\"&b\"/>\n", &Options::new().gfm()), None);
}

#[test]
fn a_section_whose_opening_mark_breaks_off_is_refused() {
    for options in [Options::new(), Options::new().gfm()] {
        for (text, at) in [
            ("<![C\u{200b}&amp;\n", 0),
            ("a <![CDATA b\n", 2),
            ("<![CDA", 0),
            ("<![CDATA[a]]> <![CD\n", 14),
            ("\\\\<![C\n", 2),
        ] {
            let found = refused(text, &options);
            assert_eq!(found, Some((Kind::Unfinished, at)), "{text:?}");
        }
        for text in [
            "<![CDATA[a]]>\n",
            "<![a\n",
            "<![",
            "\\<![C&amp;\n",
            "![CDA\n",
        ] {
            assert_eq!(refused(text, &options), None, "{text:?}");
        }
    }
    // MDX reads no HTML, and a tag cannot start so.
    let mdx = refused("a <![C\n", &Options::new().mdx());
    assert_eq!(mdx.map(|(kind, _)| kind), Some(Kind::Syntax));
}

#[test]
fn a_chat_shows_such_a_text_as_itself() {
    let profile = Profile::new(Escape::Neutral, Links::Spelled);
    let written = profile.convert_or_literal("a <![C\u{200b}&amp;");
    assert_eq!(written.written().body(), "a <![C\u{200b}&amp;");
    assert_eq!(
        written.refused().map(crate::Error::kind),
        Some("unfinished")
    );
}
