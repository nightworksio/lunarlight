use lunarlight_markdown::chat::{Escape, Fences, Heading, Links, Message, Profile};

use super::*;
use crate::Seeded;

// The profiles below are one of each kind of markup, as a caller might
// describe a target of its kind; none is any target's own.

/// A profile that marks emphasis and strong text with `marks`, one each.
fn marked(escape: Escape, links: Links, marks: [&'static str; 2]) -> Profile<'static> {
    let [emphasis, strong] = marks;
    Profile::new(escape, links)
        .emphasis(emphasis)
        .strong(strong)
}

/// A Markdown dialect: backslashes, links in angle brackets after their
/// text, headings of up to three hashes, labelled fences.
fn backslash() -> Profile<'static> {
    marked(Escape::Backslash, Links::Bracketed, ["*", "**"])
        .strike("~~")
        .heading(Heading::Hashes(3))
        .fences(Fences::Labelled)
}

/// A markup whose links and mentions are written in angle brackets:
/// entities, piped links, strong text for a heading, bare fences, a bullet
/// that is no list marker, and no sigil in text.
fn piped() -> Profile<'static> {
    marked(Escape::Entities, Links::Piped, ["_", "*"])
        .strike("~")
        .heading(Heading::Wrapped("*"))
        .fences(Fences::Bare)
        .bullet("\u{2022} ")
        .sigils(&[])
}

/// Plain text, which a target shows as it is but for its mentions, tags and
/// addresses.
fn plain() -> Profile<'static> {
    Profile::new(Escape::Neutral, Links::Spelled)
}

/// Plain text with HTML beside it, on a target that reads a link to
/// `https://mention.example/` as a mention.
fn html() -> Profile<'static> {
    plain().html().mentions(&["https://mention.example/"])
}

/// A Markdown dialect that shows each link's target as the link's text:
/// backslashes, strong text for a heading, no struck text and no fences.
fn shown() -> Profile<'static> {
    marked(Escape::Backslash, Links::Shown, ["_", "**"]).heading(Heading::Wrapped("**"))
}

/// What makes each of the profiles.
const EVERY: [fn() -> Profile<'static>; 5] = [backslash, piped, plain, html, shown];

#[test]
fn a_reading_is_what_the_profile_says_of_its_target() {
    let read = Reading::of(&backslash());
    assert_eq!(read.escape, Escaping::Backslash);
    assert!(!read.shown_links);
    assert!(!read.html);
    assert_eq!(read.sigils, backslash().broken_sigils());
    assert_ne!(read.sigils.len(), 0);
    assert_eq!(read.mention_prefixes.len(), 0);
    assert!((read.references)("lt;b"));
    assert!(!(read.references)("b"));
    assert_eq!((read.unescaped)("a\\*b"), "a*b");
    let read = Reading::of(&piped());
    assert_eq!((read.escape, read.sigils), (Escaping::Entities, &[][..]));
    let read = Reading::of(&html());
    assert_eq!(read.escape, Escaping::Neutral);
    assert!(read.html);
    assert_eq!(read.mention_prefixes, ["https://mention.example/"]);
    let written = shown().targets_as_written();
    let read = Reading::of(&written);
    assert!(read.shown_links);
    assert!(read.targets_as_written);
    assert!(!Reading::of(&shown()).targets_as_written);
}

#[test]
fn a_message_and_its_reading_are_judged_alike() {
    let profile = backslash();
    let reading = Reading::of(&profile);
    for written in ["@everyone", "plain", "[x"] {
        let message = Message::from_parts(written.to_owned(), None);
        assert_eq!(
            check(&message, &profile),
            judge(written, None, &reading),
            "{written}"
        );
        assert_eq!(
            check_literal(&message, &profile),
            judge_literal(written, None, &reading),
            "{written}"
        );
    }
}

#[test]
fn the_oracle_refuses_what_could_mention_or_link() {
    let text = |body: &str| Message::from_parts(body.to_owned(), None);
    let markup = |html: &str| Message::from_parts(String::new(), Some(html.to_owned()));
    assert!(check(&text("@everyone"), &plain()).is_err());
    assert!(check(&text("[x"), &backslash()).is_err());
    assert!(check(&text("`x"), &backslash()).is_err());
    assert!(check(&text("<@&1>"), &backslash()).is_err());
    assert!(check(&markup("<p"), &html()).is_err());
    assert!(check(&text("x\n-# small"), &backslash()).is_err());
    assert!(check(&text(">>> quote"), &backslash()).is_err());
    assert!(check(&text("a & b"), &piped()).is_err());
    assert!(check(&text("<https://a.example/?a&b>"), &piped()).is_err());
    assert!(check(&text("<https://a.example/|a & b>"), &piped()).is_err());
    assert_eq!(
        check(&text("<https://a.example/?a&amp;b|a &lt; b>"), &piped()),
        Ok(())
    );
    assert!(
        check(
            &text("[https\\:\\/\\/a\\.example\\/\\&lt\\;](https://a.example/&lt;)"),
            &shown()
        )
        .is_err()
    );
    assert_eq!(
        check(
            &text("[https\\:\\/\\/a\\.example\\/\\&lt\\;\\&b](https://a.example/\\&lt;&b)"),
            &shown()
        ),
        Ok(())
    );
    // A shown text is read as a dialect reads text: a mark in it with no
    // backslash, or one it reads as another address, is refused.
    for unread in [
        "[https://a.example/\\&lt;&b](https://a.example/\\&lt;&b)",
        "[https\\:\\/\\/a\\.example\\/*b*](https://a.example/*b*)",
        "[https\\:\\/\\/a\\.example\\/\\b](https://a.example/b)",
        "[https\\:\\/\\/a\\.example\\/\\&b](https://a.example/b)",
        "[https\\:\\/\\/a\\.example\\/\\](https://a.example/)",
    ] {
        assert!(check(&text(unread), &shown()).is_err(), "{unread}");
    }
    assert!(check(&text("#tag"), &plain()).is_err());
    assert!(check(&text("\u{FF20}everyone"), &backslash()).is_err());
    assert!(check(&text("<https://a.example>"), &shown()).is_err());
    assert!(check(&text("[x](https://a.example)"), &shown()).is_err());
    assert!(check(&text("[https://a.example](https://b.example)"), &shown()).is_err());
    assert!(check(&text("[javascript:x](javascript:x)"), &shown()).is_err());
    assert!(
        check(
            &text("[https://a.example/(](https://a.example/()"),
            &shown()
        )
        .is_err()
    );
    assert_eq!(
        check(
            &text("[https\\:\\/\\/a\\.example](https://a.example) b"),
            &shown()
        ),
        Ok(())
    );
    let masked = Message::from_parts(
        "https://a.example".to_owned(),
        Some("<a href=\"https://a.example\">b</a>".to_owned()),
    );
    assert!(check(&masked, &html()).is_err());
    // A link to the web that the profile reads as a mention is no link,
    // though the body shows it.
    let mentioned = Message::from_parts(
        "https://mention.example/u".to_owned(),
        Some("<a href=\"https://mention.example/u\">https://mention.example/u</a>".to_owned()),
    );
    assert!(check(&mentioned, &html()).is_err());
    let shown_link = Message::from_parts(
        "https://a.example/u".to_owned(),
        Some("<a href=\"https://a.example/u\">https://a.example/u</a>".to_owned()),
    );
    assert_eq!(check(&shown_link, &html()), Ok(()));
    let unshown = Message::from_parts(
        "nothing".to_owned(),
        Some("<a href=\"https://a.example\">https://a.example</a>".to_owned()),
    );
    assert!(check(&unshown, &html()).is_err());
    assert!(check(&text("a > b"), &piped()).is_err());
    assert!(check(&text("<!channel>"), &piped()).is_err());
    assert!(check(&markup("<script>x</script>"), &html()).is_err());
    assert!(check(&markup("<input type=\"checkbox\"/>"), &html()).is_err());
    assert!(
        check(
            &markup("<a href=\"https://mention.example/@a\">https://mention.example/@a</a>"),
            &html()
        )
        .is_err()
    );
    assert!(check(&text("plain"), &html()).is_err());
    assert!(check(&markup("<p>x</p>"), &plain()).is_err());
    assert_eq!(check(&markup("<p>x</p>"), &html()), Ok(()));
    assert_eq!(check(&html().convert("3. three").unwrap(), &html()), Ok(()));
    assert!(check(&markup("<ol start=\"x\">"), &html()).is_err());
    assert!(check_literal(&text("a*b"), &backslash()).is_err());
    assert!(check_literal(&text("<https://x.example>"), &piped()).is_err());
    assert!(check_literal(&markup("<p>x</p>"), &html()).is_err());
}

#[test]
fn every_two_hostile_pieces_a_profile_writes_are_judged_inert() {
    let profiles = EVERY.map(|made| made());
    for first in PIECES {
        for second in PIECES {
            let markdown = format!("{first}{second}");
            for profile in &profiles {
                let message = profile.convert(&markdown).unwrap();
                assert_eq!(
                    check(&message, profile),
                    Ok(()),
                    "{markdown:?} in {profile:?}"
                );
                let shown = profile.literal(&markdown);
                assert_eq!(
                    check_literal(&shown, profile),
                    Ok(()),
                    "{markdown:?} in {profile:?}"
                );
            }
        }
    }
}

#[test]
fn hostile_texts_are_strung_from_the_pieces_and_a_profile_writes_them_inert() {
    let profiles = EVERY.map(|made| made());
    let mut seed = Seeded::new(0x2545_F491_4F6C_DD1D);
    let mut longest = 0;
    for _ in 0..300 {
        let markdown = hostile(&mut seed, 24);
        longest = longest.max(markdown.len());
        for profile in &profiles {
            let message = profile.convert(&markdown).unwrap();
            assert_eq!(check(&message, profile), Ok(()), "{markdown:?}");
        }
    }
    assert!(longest > 24, "some text is made of many pieces");
    assert_eq!(hostile(&mut seed, 0), "");
    let one = hostile(&mut Seeded::new(1), 1);
    assert!(one.is_empty() || PIECES.contains(&one.as_str()), "{one:?}");
}

#[test]
fn a_link_to_a_mention_is_one_however_its_address_is_spelled() {
    const WEB: &[&str] = &["https://mention.example/u"];
    const CLEAR: &[&str] = &["http://mention.example"];
    const MAIL: &[&str] = &["mailto:bot@"];
    for (prefixes, url, led) in [
        (WEB, "https://mention.example/u", true),
        (WEB, "https://MENTION.example/u", true),
        (WEB, "https://mention.example:443/u", true),
        (WEB, "https://mention.example./u", true),
        (WEB, "https://mention%2Eexample/%75", true),
        (WEB, "https://a@mention.example/u", true),
        (WEB, "https://mention.example/v", false),
        (WEB, "https://mention.example", false),
        (WEB, "https://mention.example?/u", false),
        (WEB, "https://mention.example:80/u", false),
        (WEB, "http://mention.example/u", false),
        (WEB, "https://a.mention.example/u", false),
        // A prefix of no path is that of every path of its host.
        (CLEAR, "http://MENTION.example:80/u", true),
        (CLEAR, "http://MENTION.example", true),
        (CLEAR, "http://MENTION.example?u", true),
        (CLEAR, "http://MENTION.example:443/u", false),
        (MAIL, "mailto:bot%40b.example", true),
        (MAIL, "mailto:a@b.example", false),
    ] {
        let linked =
            Message::from_parts(url.to_owned(), Some(format!("<a href=\"{url}\">{url}</a>")));
        // The text may hold an `@`, which is no matter here.
        let profile = plain().sigils(&[]).html().mentions(prefixes);
        let judged = check(&linked, &profile);
        assert_eq!(judged.is_err(), led, "{url}: {judged:?}");
    }
}

#[test]
fn an_underscore_in_a_target_kept_as_written_stands_between_two_words() {
    let kept = shown().targets_as_written();
    let judged = |profile: &Profile<'_>, url: &str| {
        let body = format!("[{url}]({url})");
        backslashed(&body, &Reading::of(profile)).is_ok()
    };
    assert!(judged(&kept, "https://example.org/a_b__c"));
    for open in [
        "https://example.org/_b",
        "https://example.org/a_/b",
        "https://example.org/a b",
    ] {
        assert!(!judged(&kept, open), "{open}");
    }
    // A dialect whose targets are escaped has none that is not.
    assert!(!judged(&shown(), "https://example.org/a_b"));
}

#[test]
fn a_link_that_shows_its_target_is_none_where_links_are_written_otherwise() {
    let body = "[https://example.org/a](https://example.org/a)";
    let kept = shown().targets_as_written();
    assert_eq!(backslashed(body, &Reading::of(&kept)), Ok(()));
    let refused = backslashed(body, &Reading::of(&backslash())).unwrap_err();
    assert!(refused.starts_with("a masked link bracket"), "{refused}");
}
