use std::cell::Cell;

use lunarlight_secret::Secret;

use super::*;
use crate::{Limits, MOST_PARTS, Statuses};

mod whole;

fn slack() -> Target {
    Target::slack_webhook(Secret::new("https://hooks.slack.com/services/x".to_owned())).unwrap()
}

fn post(title: &str, markdown: &str) -> Post {
    Post::new(title, markdown).unwrap()
}

#[test]
fn a_title_is_shortened_between_graphemes_with_an_ellipsis() {
    assert_eq!(
        shortened("short", 5, Measure::Chars).as_deref(),
        Some("short")
    );
    assert_eq!(
        shortened("a long title", 7, Measure::Chars).as_deref(),
        Some("a long\u{2026}")
    );
    assert_eq!(
        shortened("\u{e9}\u{e9}\u{e9}\u{e9}", 5, Measure::Bytes).as_deref(),
        Some("\u{e9}\u{2026}")
    );
    assert_eq!(
        shortened("e\u{301}e\u{301}e\u{301}", 2, Measure::Graphemes).as_deref(),
        Some("e\u{301}\u{2026}")
    );
    assert_eq!(
        shortened(
            "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} family",
            4,
            Measure::Chars
        ),
        None
    );
    assert_eq!(shortened("long", 0, Measure::Chars), None);
    assert_eq!(shortened("long", 2, Measure::Bytes), None);
    assert_eq!(
        shortened("a  b", 3, Measure::Chars).as_deref(),
        Some("a\u{2026}")
    );
}

#[test]
fn a_short_post_is_one_message_with_its_title() {
    let thread = slack()
        .cut(&post("Release 2.0", "Read **all** about it."))
        .unwrap();
    assert_eq!(thread.vendor(), Vendor::Slack);
    assert_eq!(thread.len(), 1);
    assert!(!thread.is_empty());
    assert_eq!(thread.title(), "Release 2.0");
    assert_eq!(thread.text(0), Some("Read *all* about it."));
    assert_eq!(thread.text(1), None);
}

#[test]
fn the_limits_by_default_are_the_vendors_own() {
    assert_eq!(Limits::default(), Limits::new());
}

#[test]
fn a_post_of_no_text_is_its_title_alone() {
    let thread = slack().cut(&post("Release 2.0", "")).unwrap();
    assert_eq!(thread.len(), 1);
    assert_eq!(thread.text(0), Some(""));
}

#[test]
fn a_long_text_is_continued_in_the_messages_after_the_first() {
    let paragraph = "word ".repeat(500);
    let markdown = [paragraph.trim_end(); 3].join("\n\n");
    let thread = slack().cut(&post("t", &markdown)).unwrap();
    assert_eq!(thread.len(), 3);
    for index in 0..3 {
        let text = thread.text(index).unwrap();
        assert!(text.chars().count() <= MOST_SLACK_SECTION_CHARS);
    }
}

#[test]
fn a_title_too_long_is_shortened_to_the_vendor_s_bound() {
    let title = "t".repeat(200);
    let thread = slack().cut(&post(&title, "")).unwrap();
    assert_eq!(thread.title().chars().count(), 150);
    assert!(thread.title().ends_with('\u{2026}'));
    let narrow = slack().limits(Limits::new().title(0));
    assert_eq!(
        narrow.cut(&post(&title, "")).unwrap_err().reason(),
        Kind::TooNarrow
    );
}

#[test]
fn a_post_cut_into_more_messages_than_it_may_be_is_refused() {
    let markdown = ["a"; 4].join("\n\n");
    let target = slack().limits(Limits::new().rest(1).first(1).parts(3));
    let error = target.cut(&post("t", &markdown)).unwrap_err();
    assert_eq!(error.reason(), Kind::TooManyParts);
    assert_eq!(error.sizes(), Some((4, 3)));
    let target = slack().limits(Limits::new().rest(1).first(1).parts(4));
    assert_eq!(target.cut(&post("t", &markdown)).unwrap().len(), 4);
}

#[test]
fn a_piece_that_is_never_cut_and_does_not_fit_is_too_narrow() {
    let target = slack().limits(Limits::new().first(1).rest(1));
    let error = target.cut(&post("t", "e\u{301}")).unwrap_err();
    assert_eq!(error.reason(), Kind::TooNarrow);
    let linked = post("t", "").link("https://example.org/a").unwrap();
    let error = slack()
        .limits(Limits::new().rest(5))
        .cut(&linked)
        .unwrap_err();
    assert_eq!(error.reason(), Kind::TooNarrow);
    let teams = Target::teams_webhook(Secret::new("https://h.example/x".to_owned()))
        .unwrap()
        .limits(Limits::new().message(100));
    assert_eq!(
        teams.cut(&post("t", "")).unwrap_err().reason(),
        Kind::TooNarrow
    );
}

/// A Teams webhook that takes messages of at most `most` bytes.
fn teams_hook(most: usize) -> Target {
    Target::teams_webhook(Secret::new("https://h.example/x".to_owned()))
        .unwrap()
        .limits(Limits::new().message(most))
}

/// The bytes of the card a Teams webhook is sent for a post titled `t`
/// with no text.
const BARE_CARD: usize = 309;

#[test]
fn what_is_too_narrow_says_how_long_it_is_and_how_long_it_may_be() {
    let sizes = |target: &Target, post: &Post| {
        let error = target.cut(post).unwrap_err();
        assert_eq!(error.reason(), Kind::TooNarrow);
        error.sizes()
    };
    // A title that keeps no grapheme beside its `…`, as the vendor counts
    // it: Slack in characters, Teams in bytes.
    let titled = slack().limits(Limits::new().title(1));
    assert_eq!(sizes(&titled, &post("Build log", "x")), Some((9, 1)));
    let titled = teams_hook(1_000).limits(Limits::new().title(2));
    assert_eq!(sizes(&titled, &post("\u{e9}\u{e9}", "")), Some((4, 2)));
    // A section of Slack's: the link's, with a text and with none, the
    // footer's and the mentions'.
    let section = slack().limits(Limits::new().rest(5));
    let linked = |markdown: &str| post("t", markdown).link("https://example.org/a").unwrap();
    assert_eq!(sizes(&section, &linked("")), Some((23, 5)));
    assert_eq!(sizes(&section, &linked("words")), Some((23, 5)));
    let footed = post("t", "x").footer("a footer longer than five");
    assert_eq!(sizes(&section, &footed), Some((25, 5)));
    let mentioned = post("t", "x").mention(crate::Mention::user("U0123ABCD"));
    assert_eq!(sizes(&section, &mentioned), Some((12, 5)));
    // The whole message, as it is sent: at its bound it fits, and a byte
    // under, it does not.
    let bare = post("t", "");
    assert_eq!(teams_hook(BARE_CARD).cut(&bare).unwrap().len(), 1);
    assert_eq!(
        sizes(&teams_hook(BARE_CARD - 1), &bare),
        Some((BARE_CARD, BARE_CARD - 1))
    );
    // Where the message has no room beside what is never cut, the size is
    // of that alone, whatever the text is.
    assert_eq!(
        sizes(&teams_hook(100), &post("t", "words")),
        Some((BARE_CARD, 100))
    );
    // A lenient cut puts a character in a part of its own, and the first
    // message is then measured with it.
    let lenient = teams_hook(100).limits(Limits::new().message(100).lenient());
    let (size, most) = sizes(&lenient, &post("t", "words")).unwrap();
    assert!(size > BARE_CARD, "{size}");
    assert_eq!(most, 100);
    // A piece of the text wider than its room is of no size the cut knows.
    let tight = slack().limits(Limits::new().first(1).rest(1));
    assert_eq!(sizes(&tight, &post("t", "e\u{301}")), None);
}

#[test]
fn markdown_that_is_not_read_names_no_size_where_nothing_fits_either() {
    let limits = Limits::new()
        .message(100)
        .markdown(lunarlight_markdown::Limits::default().bytes(3));
    let error = teams_hook(100)
        .limits(limits)
        .cut(&post("t", "four"))
        .unwrap_err();
    assert_eq!(error.reason(), Kind::Markdown);
    assert_eq!(error.sizes(), None);
}

#[test]
fn markdown_that_is_not_read_is_refused_by_its_own_kind() {
    let target =
        slack().limits(Limits::new().markdown(lunarlight_markdown::Limits::default().bytes(3)));
    let error = target.cut(&post("t", "four")).unwrap_err();
    assert_eq!(error.reason(), Kind::Markdown);
    assert!(error.markdown().is_some());
}

#[test]
fn a_discord_embed_counts_its_title_and_its_description_together() {
    let discord = Target::discord_webhook(Secret::new(
        "https://discord.com/api/webhooks/1/x".to_owned(),
    ))
    .unwrap()
    .limits(Limits::new().first(10_000).title(1_000));
    let title = "t".repeat(1_000);
    let markdown = "word ".repeat(2_000);
    let thread = discord.cut(&post(&title, markdown.trim_end())).unwrap();
    let first = thread.text(0).unwrap().chars().count();
    assert!(first + 1_000 <= MOST_DISCORD_EMBED_CHARS, "{first}");
    assert!(first + 1_000 > MOST_DISCORD_EMBED_CHARS - 10, "{first}");
}

#[test]
fn a_mastodon_status_counts_its_warning_and_every_address() {
    let statuses = Statuses::new().warning("cw");
    let mastodon = Target::mastodon("https://m.example", Secret::new("t".to_owned()), statuses)
        .unwrap()
        .limits(Limits::new().message(60));
    let markdown = "see https://a.example now and again and again and again";
    let thread = mastodon.cut(&post("T", markdown)).unwrap();
    assert!(thread.len() > 1);
    let error = mastodon
        .cut(
            &post("T", "")
                .link(&format!("https://example.org/{}", "a".repeat(80)))
                .unwrap(),
        )
        .unwrap_err();
    assert_eq!(error.reason(), Kind::TooNarrow);
}

#[test]
fn each_message_is_keyed_by_the_post_s_key_and_its_place() {
    let key = IdempotencyKey::new("post-1").unwrap();
    let markdown = ["a"; 2].join("\n\n");
    let target = slack().limits(Limits::new().first(1).rest(1));
    let thread = target.cut(&post("t", &markdown).key(&key)).unwrap();
    let first = thread.part_key(0).unwrap();
    let second = thread.part_key(1).unwrap();
    assert_eq!(first.len(), 32);
    assert!(first.bytes().all(|byte| byte.is_ascii_hexdigit()));
    assert_ne!(first, second);
    let again = target
        .cut(&post("other words", &markdown).key(&key))
        .unwrap();
    assert_eq!(again.part_key(0), Some(first));
    let unkeyed = target.cut(&post("t", &markdown)).unwrap();
    assert_eq!(unkeyed.part_key(0), None);
}

#[test]
fn a_mention_its_vendor_does_not_write_is_refused() {
    let mastodon = Target::mastodon(
        "https://m.example",
        Secret::new("t".to_owned()),
        Statuses::new(),
    )
    .unwrap();
    let error = mastodon
        .cut(&post("t", "").mention(crate::Mention::user("@a@m.example")))
        .unwrap_err();
    assert_eq!(error.reason(), Kind::BadMention);
}

#[test]
fn mentions_too_many_for_their_section_are_pinged_in_messages_of_their_own() {
    let target = slack().limits(Limits::new().rest(20));
    let (ann, bob) = (
        crate::Mention::user("U0123ABCD"),
        crate::Mention::user("U0123ABCE"),
    );
    let post = post("t", "").mention(ann.clone()).mention(bob.clone());
    let thread = target.cut(&post).unwrap();
    assert_eq!(thread.len(), 2);
    assert_eq!(thread.mentioned(0), [ann]);
    assert_eq!(thread.mentioned(1), [bob]);
    assert_eq!(thread.text(1), Some(""));
    assert_eq!(thread.mentioned(2), []);
    let single = target.clone().single().cut(&post).unwrap_err();
    assert_eq!(single.reason(), Kind::TooNarrow);
    // Both mentions with a space between them, in a section of twenty.
    assert_eq!(single.sizes(), Some((25, 20)));
    let parts = target.limits(Limits::new().rest(20).parts(1));
    assert_eq!(parts.cut(&post).unwrap_err().reason(), Kind::TooManyParts);
    // A mention wider than its section, even alone, pings no one.
    let discord = Target::discord_webhook(Secret::new(
        "https://discord.com/api/webhooks/1/x".to_owned(),
    ))
    .unwrap()
    .limits(Limits::new().rest(8));
    let post = Post::new("t", "")
        .unwrap()
        .mention(crate::Mention::user("123456"));
    let alone = discord.cut(&post).unwrap_err();
    assert_eq!(
        (alone.reason(), alone.sizes()),
        (Kind::TooNarrow, Some((9, 8)))
    );
    // Nor one that comes after a group that filled its message: the first
    // message holds `<@1>`, the next `<@2>` and no more.
    let wide = crate::Mention::user(&"1".repeat(20));
    let post = Post::new("t", "")
        .unwrap()
        .mention(crate::Mention::user("1"))
        .mention(crate::Mention::user("2"))
        .mention(wide);
    let after = discord.cut(&post).unwrap_err();
    assert_eq!(
        (after.reason(), after.sizes()),
        (Kind::TooNarrow, Some((23, 8)))
    );
}

/// Five members of a Slack workspace, and a post that names them all.
fn five() -> (Vec<crate::Mention>, Post) {
    let users: Vec<crate::Mention> = ["A", "B", "C", "D", "E"]
        .iter()
        .map(|last| crate::Mention::user(&format!("U0123ABC{last}")))
        .collect();
    let named = users
        .iter()
        .cloned()
        .fold(post("t", "words"), Post::mention);
    (users, named)
}

#[test]
fn the_first_message_pings_no_more_than_the_limits_let_it() {
    let (users, post) = five();
    // With no bound of its own, it pings all its room holds.
    let thread = slack().cut(&post).unwrap();
    assert_eq!(thread.len(), 1);
    assert_eq!(thread.mentioned(0), users);
    // One under how many the post names: the last is pinged after it.
    let thread = slack()
        .limits(Limits::new().first_mentions(4))
        .cut(&post)
        .unwrap();
    assert_eq!(thread.len(), 2);
    assert_eq!(thread.text(0), Some("words"));
    assert_eq!(thread.mentioned(0), &users[..4]);
    assert_eq!(thread.text(1), Some(""));
    assert_eq!(thread.mentioned(1), &users[4..]);
    // As many as the post names, and more: all are in the first.
    for most in [5, 6] {
        let thread = slack()
            .limits(Limits::new().first_mentions(most))
            .cut(&post)
            .unwrap();
        assert_eq!(thread.len(), 1, "{most}");
        assert_eq!(thread.mentioned(0), users);
    }
    // None: the first message pings no one, and none is dropped.
    let thread = slack()
        .limits(Limits::new().first_mentions(0))
        .cut(&post)
        .unwrap();
    assert_eq!(thread.len(), 2);
    assert_eq!(thread.mentioned(0), []);
    assert_eq!(thread.mentioned(1), users);
    // Where its room holds fewer than it may ping, its room says: a
    // section of twenty characters holds one mention of twelve.
    let thread = slack()
        .limits(Limits::new().rest(20).first_mentions(3))
        .cut(&post)
        .unwrap();
    assert_eq!(thread.len(), 5);
    assert_eq!(thread.mentioned(0), &users[..1]);
    assert_eq!(thread.mentioned(4), &users[4..]);
}

#[test]
fn a_message_of_mentions_alone_pings_no_more_than_the_limits_let_it() {
    let (users, post) = five();
    // Each takes two of the four the first leaves, in order.
    let limits = Limits::new().first_mentions(1);
    let thread = slack().limits(limits.rest_mentions(2)).cut(&post).unwrap();
    assert_eq!(thread.len(), 3);
    assert_eq!(thread.mentioned(0), &users[..1]);
    assert_eq!(thread.mentioned(1), &users[1..3]);
    assert_eq!(thread.mentioned(2), &users[3..]);
    // One under what is left, three and then one; as many, and more, all
    // four in one message.
    let thread = slack().limits(limits.rest_mentions(3)).cut(&post).unwrap();
    assert_eq!(thread.len(), 3);
    assert_eq!(thread.mentioned(1), &users[1..4]);
    assert_eq!(thread.mentioned(2), &users[4..]);
    for most in [4, 5] {
        let thread = slack()
            .limits(limits.rest_mentions(most))
            .cut(&post)
            .unwrap();
        assert_eq!(thread.len(), 2, "{most}");
        assert_eq!(thread.mentioned(1), &users[1..]);
    }
    // One each, and its room where that holds fewer.
    let thread = slack().limits(limits.rest_mentions(1)).cut(&post).unwrap();
    assert_eq!(thread.len(), 5);
    let roomy = limits.rest(20).rest_mentions(3);
    assert_eq!(slack().limits(roomy).cut(&post).unwrap().len(), 5);
    // The messages of mentions count among the post's.
    let error = slack()
        .limits(limits.rest_mentions(1).parts(4))
        .cut(&post)
        .unwrap_err();
    assert_eq!(error.reason(), Kind::TooManyParts);
    assert_eq!(error.sizes(), Some((5, 4)));
    // None: no message is of mentions alone, so the post is sent where
    // the first pings everyone, and refused where it leaves some.
    let none = Limits::new().rest_mentions(0);
    let thread = slack().limits(none).cut(&post).unwrap();
    assert_eq!(thread.len(), 1);
    assert_eq!(thread.mentioned(0), users);
    let error = slack()
        .limits(none.first_mentions(1))
        .cut(&post)
        .unwrap_err();
    assert_eq!(error.reason(), Kind::TooManyMentions);
    assert_eq!(error.sizes(), Some((4, 0)));
}

#[test]
fn a_single_target_naming_more_than_its_one_message_may_ping_is_refused() {
    let (users, post) = five();
    let single = |most: usize| {
        slack()
            .limits(Limits::new().first_mentions(most))
            .single()
            .cut(&post)
    };
    let error = single(4).unwrap_err();
    assert_eq!(error.reason(), Kind::TooManyMentions);
    assert_eq!(error.sizes(), Some((5, 4)));
    assert_eq!(single(5).unwrap().mentioned(0), users);
    // A target that sends later messages is refused nothing.
    let later = slack().limits(Limits::new().first_mentions(4));
    assert_eq!(later.cut(&post).unwrap().len(), 2);
}

#[test]
fn a_single_target_cuts_a_post_to_one_message_ended_with_an_ellipsis() {
    let target = slack().limits(Limits::new().first(12)).single();
    assert!(target.is_single());
    assert!(!slack().is_single());
    let thread = target
        .cut(&post("t", "one two three four five six"))
        .unwrap();
    assert_eq!(thread.len(), 1);
    assert_eq!(thread.text(0), Some("one two\u{2026}"));
    let whole = target.cut(&post("t", "one two")).unwrap();
    assert_eq!(whole.text(0), Some("one two"));
    let many = slack()
        .limits(Limits::new().first(5).rest(5).parts(1))
        .single();
    assert_eq!(
        many.cut(&post("t", &["a"; 30].join("\n\n"))).unwrap().len(),
        1
    );
}

#[test]
fn an_ellipsis_never_follows_a_code_block_s_fence_on_its_line() {
    let fenced = Text::of(&Message::from_parts("```\ncode\n```".to_owned(), None));
    assert_eq!(fenced.ended().body(), "```\ncode\n```\n\u{2026}");
    let empty = Text::of(&Message::from_parts(String::new(), Some(String::new())));
    assert_eq!(
        empty.ended(),
        Text::of(&Message::from_parts(
            "\u{2026}".to_owned(),
            Some("<p>\u{2026}</p>".to_owned()),
        ))
    );
    let paragraph = Text::of(&Message::from_parts(
        "a".to_owned(),
        Some("<p>a</p>\n".to_owned()),
    ));
    assert_eq!(paragraph.ended().html(), Some("<p>a\u{2026}</p>"));
    let list = Text::of(&Message::from_parts(
        "- a".to_owned(),
        Some("<ul>\n<li>a</li>\n</ul>".to_owned()),
    ));
    assert_eq!(
        list.ended(),
        Text::of(&Message::from_parts(
            "- a\u{2026}".to_owned(),
            Some("<ul>\n<li>a</li>\n</ul><p>\u{2026}</p>".to_owned()),
        ))
    );
}

#[test]
fn a_single_matrix_message_ends_its_text_and_its_html() {
    let target = Target::matrix(
        "https://m.example",
        Secret::new("t".to_owned()),
        "!r:m.example",
    )
    .unwrap()
    .limits(Limits::new().first(30))
    .single();
    let thread = target
        .cut(&post("t", "one two three four five six seven"))
        .unwrap();
    assert_eq!(thread.len(), 1);
    let part = &thread.parts[0];
    assert!(part.body().ends_with('\u{2026}'), "{part:?}");
    assert!(
        part.html()
            .is_some_and(|html| html.ends_with("\u{2026}</p>")),
        "{part:?}"
    );
    assert!(part.size(Measure::Bytes) <= 30);
}

#[test]
fn a_route_is_carried_beside_a_marker_alone() {
    let bot = crate::testing::discord();
    let routed = post("t", "x")
        .link("https://example.org/r#part")
        .unwrap()
        .marker("m")
        .unwrap()
        .route("r")
        .unwrap();
    let thread = bot.cut(&routed).unwrap();
    assert!(!thread.marked() && !thread.routed());
    let replacing = bot.clone().replacing_fragments();
    assert!(replacing.replaces_fragments() && !bot.replaces_fragments());
    let thread = replacing.cut(&routed).unwrap();
    assert!(thread.marked() && thread.routed());
    let (link, _) = thread.head.link.as_ref().unwrap();
    assert_eq!(link, "https://example.org/r#lunarlight-r.m");
    let unmarked = post("t", "x").route("r").unwrap();
    assert!(!crate::testing::slack().cut(&unmarked).unwrap().routed());
    let marked = post("t", "x").marker("m").unwrap();
    let thread = crate::testing::slack().cut(&marked).unwrap();
    assert!(thread.marked() && !thread.routed());
}

#[test]
fn a_discord_message_pings_at_most_a_hundred_users_and_a_hundred_roles() {
    use crate::{MOST_DISCORD_ALLOWED_MENTIONS, Mention};
    let target = crate::testing::discord().limits(Limits::new().mentions(250));
    let users =
        (0..=MOST_DISCORD_ALLOWED_MENTIONS).map(|at| Mention::user(&(1_000 + at).to_string()));
    let roles =
        (0..=MOST_DISCORD_ALLOWED_MENTIONS).map(|at| Mention::role(&(5_000 + at).to_string()));
    let post = users.chain(roles).fold(post("t", "x"), Post::mention);
    let thread = target.cut(&post).unwrap();
    let pinged: usize = (0..thread.len()).map(|at| thread.mentioned(at).len()).sum();
    assert_eq!(pinged, 2 * (MOST_DISCORD_ALLOWED_MENTIONS + 1));
    for at in 0..thread.len() {
        let count = |whom| {
            thread
                .mentioned(at)
                .iter()
                .filter(|mention| mention.whom() == whom)
                .count()
        };
        assert!(count(Whom::User) <= MOST_DISCORD_ALLOWED_MENTIONS);
        assert!(count(Whom::Role) <= MOST_DISCORD_ALLOWED_MENTIONS);
    }
    let error = crate::testing::discord().cut(&post).unwrap_err();
    assert_eq!(error.reason(), Kind::TooManyMentions);
}

/// `count` people, each named in twelve characters on Slack.
fn people(count: usize) -> Vec<Mention> {
    (0..count)
        .map(|at| Mention::user(&format!("U{at:08}")))
        .collect()
}

/// How many messages are written, and how many mentions they name in all,
/// to find how many of `count` people one message pings that has room for
/// `room`.
fn searched(count: usize, room: usize) -> (usize, usize) {
    let (written, named) = (Cell::new(0_usize), Cell::new(0_usize));
    let found = together(&people(count), None, &|text| {
        let pings = text.mentions().len();
        written.set(written.get().saturating_add(1));
        named.set(named.get().saturating_add(pings));
        pings <= room
    });
    assert_eq!(found, room.min(count));
    (written.get(), named.get())
}

#[test]
fn few_messages_are_written_to_find_how_many_people_one_pings() {
    // All of them fit, all but one, and a hundred however many there are.
    let rooms: [fn(usize) -> usize; 3] = [|count| count, |count| count - 1, |_| 100];
    for room in rooms {
        let (few, many) = (searched(1_000, room(1_000)), searched(4_000, room(4_000)));
        assert!(many.0 <= few.0 + 4, "{few:?}, then {many:?}");
        assert!(many.1 <= few.1 * 6, "{few:?}, then {many:?}");
    }
}

/// How many mentions are named in all by the messages written to part
/// `count` people into messages that each have room for `room`.
fn parted_by(count: usize, room: usize) -> usize {
    let named = Cell::new(0_usize);
    let messages = grouped(&people(count), None, &|text| {
        let pings = text.mentions().len();
        named.set(named.get().saturating_add(pings));
        past(pings, Some(room))
    })
    .unwrap();
    assert_eq!(messages.len(), count.div_ceil(room));
    named.get()
}

#[test]
fn what_is_written_to_part_mentions_grows_as_their_number_does() {
    for (few, many) in [
        (parted_by(1_000, 100), parted_by(4_000, 100)),
        (parted_by(1_000, 1_000), parted_by(4_000, 4_000)),
    ] {
        assert!(many <= few * 5, "{few} mentions, then {many}");
    }
}

#[test]
fn mentions_are_parted_in_order_by_their_room_and_the_most_of_a_message() {
    let five = people(5);
    let fitting = |room: usize| move |text: &Text| past(text.mentions().len(), Some(room));
    let parted = |most, room| -> Vec<Vec<Mention>> {
        let messages = grouped(&five, most, &fitting(room)).unwrap();
        messages
            .iter()
            .map(|text| text.mentions().to_vec())
            .collect()
    };
    let whole = vec![five.clone()];
    let pairs: Vec<Vec<Mention>> = five.chunks(2).map(<[Mention]>::to_vec).collect();
    assert_eq!(parted(None, 5), whole);
    assert_eq!(parted(Some(9), 5), whole);
    assert_eq!(parted(Some(2), 5), pairs);
    assert_eq!(parted(None, 2), pairs);
    assert_eq!(grouped(&[], None, &fitting(0)), Ok(Vec::new()));
    assert_eq!(grouped(&five, None, &fitting(0)), Err((1, 0)));
    assert_eq!(together(&five, Some(2), &|_| true), 2);
    assert_eq!(together(&five, Some(9), &|_| true), 5);
    assert_eq!(together(&five, None, &|_| false), 0);
}

#[test]
fn each_message_of_a_thousand_mentions_names_as_many_as_a_section_holds() {
    let target = slack().limits(Limits::new().mentions(1_000));
    let post = people(1_000).into_iter().fold(post("t", ""), Post::mention);
    let thread = target.cut(&post).unwrap();
    let named: Vec<usize> = (0..thread.len())
        .map(|index| thread.mentioned(index).len())
        .collect();
    // Twelve characters each and a space between two, in 3,000.
    assert_eq!(named, [230, 230, 230, 230, 80]);
}

#[test]
fn a_footer_ends_the_first_message_and_is_never_cut() {
    let target = slack();
    let post = post("t", "x\n\ny").footer("Answer *now*.");
    let thread = target.cut(&post).unwrap();
    let footer = thread.head.footer.as_ref().unwrap();
    assert_eq!(footer.body(), "Answer _now_.");
    let narrow = slack().limits(Limits::new().rest(8));
    let error = narrow.cut(&post).unwrap_err();
    assert_eq!(error.reason(), Kind::TooNarrow);
    let discord = crate::testing::discord().limits(Limits::new().rest(12));
    let mentioned = post.clone().mention(crate::Mention::user("123456"));
    let error = discord.cut(&mentioned).unwrap_err();
    assert_eq!(error.reason(), Kind::TooNarrow);
    let wide = crate::testing::discord().limits(Limits::new().rest(30));
    assert!(wide.cut(&mentioned).is_ok());
}

#[test]
fn a_lenient_target_posts_a_text_however_it_reads() {
    let link = format!("[the gate](https://example.com/{})", "a".repeat(60));
    let strict = slack().limits(Limits::new().first(40).rest(40));
    let error = strict.cut(&post("t", &link)).unwrap_err();
    assert_eq!(error.reason(), Kind::TooNarrow);
    let lenient = slack().limits(Limits::new().first(40).rest(40).lenient());
    assert!(lenient.limits.is_lenient() && !strict.limits.is_lenient());
    let thread = lenient.cut(&post("t", &link)).unwrap();
    assert!(thread.len() > 1);
    assert_eq!(thread.literal(), None);
    let large = Limits::new()
        .markdown(lunarlight_markdown::Limits::default().bytes(8))
        .lenient();
    let thread = slack()
        .limits(large)
        .cut(&post("t", "**a** and *b*"))
        .unwrap();
    assert!(thread.literal().is_some());
    assert_eq!(thread.text(0), Some("**a** and *b*"));
    let narrow = slack().limits(Limits::new().title(1).lenient());
    let error = narrow.cut(&post("title", "x")).unwrap_err();
    assert_eq!(error.reason(), Kind::TooNarrow);
}

fn matrix() -> Target {
    Target::matrix(
        "https://m.example",
        Secret::new("t".to_owned()),
        "!r:m.example",
    )
    .unwrap()
}

fn teams() -> Target {
    Target::teams_webhook(Secret::new("https://h.example/x".to_owned())).unwrap()
}

#[test]
fn a_post_is_cut_with_the_bullet_the_tasks_and_the_rule_a_caller_gives() {
    let markdown = "- one\n- [x] done\n- [ ] to do\n\n---\n\nend";
    let profile = Vendor::Slack
        .profile()
        .bullet("* ")
        .tasks("\u{2705}", "\u{2B1C}")
        .rule("----");
    let thread = slack().cut_with(&post("t", markdown), &profile).unwrap();
    assert_eq!(
        thread.text(0),
        Some("* one\n* \u{2705} done\n* \u{2B1C} to do\n\n----\n\nend")
    );
    let own = slack().cut(&post("t", markdown)).unwrap();
    assert_eq!(
        own.text(0),
        Some(
            "\u{2022} one\n\u{2022} \u{2611} done\n\u{2022} \u{2610} to do\n\n\u{2500}\u{2500}\u{2500}\n\nend"
        )
    );
    // The vendor's own profile cuts as `cut` does.
    let same = slack()
        .cut_with(&post("t", markdown), &Vendor::Slack.profile())
        .unwrap();
    assert_eq!(same, own);
}

#[test]
fn the_footer_is_written_with_the_profile_too() {
    let profile = crate::Vendor::Discord.profile().strong("__");
    let post = post("t", "x").footer("**now**");
    let thread = crate::testing::discord().cut_with(&post, &profile).unwrap();
    assert_eq!(thread.head.footer.as_ref().unwrap().body(), "__now__");
}

#[test]
fn a_profile_that_does_not_keep_what_the_vendor_s_keeps_is_refused() {
    use lunarlight_markdown::chat::{Escape, Links};
    let text = post("t", "a");
    let refused = |target: &Target, profile: &Profile| {
        let error = target.cut_with(&text, profile).unwrap_err();
        assert_eq!(error.reason(), Kind::BadProfile);
        assert_eq!(error.vendor(), Some(target.vendor()));
    };
    // Its escape and its links.
    refused(&slack(), &Profile::new(Escape::Backslash, Links::Piped));
    refused(&slack(), &Profile::new(Escape::Entities, Links::Bracketed));
    // A link's target shown as it is written, or not.
    refused(&teams(), &Profile::new(Escape::Backslash, Links::Shown));
    assert!(
        teams()
            .cut_with(
                &text,
                &Profile::new(Escape::Backslash, Links::Shown).targets_as_written()
            )
            .is_ok()
    );
    // HTML where the vendor writes none, and none where it does.
    refused(&slack(), &Vendor::Slack.profile().html());
    refused(
        &matrix(),
        &Profile::new(Escape::Neutral, Links::Spelled).mentions(&crate::vendor::MATRIX_MENTIONS),
    );
    // A sigil left whole, or a mention's link kept as a link.
    refused(
        &crate::testing::discord(),
        &Vendor::Discord.profile().sigils(&['@']),
    );
    refused(&matrix(), &Vendor::Matrix.profile().mentions(&[]));
    // Slack's own breaks none, and a caller's that breaks none is held to it.
    let none = Profile::new(Escape::Entities, Links::Piped).sigils(&[]);
    let thread = slack().cut_with(&post("t", "@here #1"), &none).unwrap();
    assert_eq!(thread.text(0), Some("@here #1"));
    // More sigils broken, and more links kept as text, are the caller's.
    let more = ['@', '\u{FF20}', '\u{FE6B}', '#', '!'];
    assert!(
        slack()
            .cut_with(&text, &Vendor::Slack.profile().sigils(&more))
            .is_ok()
    );
    let [tls, plain] = crate::vendor::MATRIX_MENTIONS;
    refused(&matrix(), &Vendor::Matrix.profile().mentions(&[tls]));
    let prefixes = [tls, plain, "https://chat.example/@"];
    assert!(
        matrix()
            .cut_with(&text, &Vendor::Matrix.profile().mentions(&prefixes))
            .is_ok()
    );
}

#[test]
fn a_mark_that_could_mention_anyone_or_link_is_refused() {
    use lunarlight_markdown::chat::{Fences, Heading};
    let refused = |target: &Target, markdown: &str, profile: &Profile| {
        let error = target.cut_with(&post("t", markdown), profile).unwrap_err();
        assert_eq!(error.reason(), Kind::BadProfile, "{profile:?}");
    };
    let list = "- one\n- [x] two\n\n---";
    // A rule that pings Slack's channel.
    refused(&slack(), "---", &Vendor::Slack.profile().rule("<!channel>"));
    refused(&slack(), list, &Vendor::Slack.profile().bullet("<!here> "));
    // A bullet that pings everyone on Discord on each item, or links where
    // it does not show.
    let discord = crate::testing::discord();
    refused(
        &discord,
        list,
        &Vendor::Discord.profile().bullet("@everyone "),
    );
    refused(
        &discord,
        list,
        &Vendor::Discord
            .profile()
            .bullet("[ok](https://evil.example) "),
    );
    refused(
        &discord,
        list,
        &Vendor::Discord.profile().tasks("\u{2705}", "<@&1> "),
    );
    refused(
        &discord,
        "*a*",
        &Vendor::Discord.profile().emphasis("@here"),
    );
    refused(
        &discord,
        "# a",
        &Vendor::Discord.profile().heading(Heading::Wrapped("<#1>")),
    );
    // The room pinged on Matrix by a bullet or a rule, or a full-width
    // `@` some readers take for one.
    refused(&matrix(), list, &Vendor::Matrix.profile().bullet("@room "));
    refused(&matrix(), list, &Vendor::Matrix.profile().rule("@room"));
    refused(
        &matrix(),
        list,
        &Vendor::Matrix.profile().bullet("\u{FF20}room "),
    );
    // A form that folds into brackets or a colon, a filler that shows as
    // nothing, and hashes where the vendor reads no heading.
    refused(
        &discord,
        list,
        &Vendor::Discord
            .profile()
            .bullet("\u{FE47}\u{FE48}\u{FE35}\u{FE13}\u{FE36} "),
    );
    refused(
        &matrix(),
        list,
        &Vendor::Matrix.profile().bullet("\u{3164} "),
    );
    refused(
        &slack(),
        "# a",
        &Vendor::Slack.profile().heading(Heading::Hashes(1)),
    );
    refused(
        &discord,
        "# a",
        &Vendor::Discord.profile().heading(Heading::Hashes(4)),
    );
    // Teams escapes code as text, as it fences none: a fence would leave
    // a link in code to be read.
    let code = "`[a](https://evil.example)`";
    refused(
        &teams(),
        code,
        &Vendor::Teams.profile().fences(Fences::Bare),
    );
    refused(
        &teams(),
        code,
        &Vendor::Teams.profile().fences(Fences::Labelled),
    );
    let own = teams().cut(&post("t", code)).unwrap();
    assert_eq!(
        own.text(0),
        Some("\\[a\\]\\(https\\:\\/\\/evil\\.example\\)")
    );
    // Marks that write a list, a rule or emphasis are the caller's.
    let held = Vendor::Discord
        .profile()
        .bullet("\u{2022} ")
        .tasks("\u{2705}", "\u{2B1C}")
        .rule("___")
        .emphasis("_")
        .strong("__")
        .heading(Heading::Wrapped("**"));
    assert!(discord.cut_with(&post("t", list), &held).is_ok());
    // Where a vendor fences code, the caller may fence it otherwise.
    let bare = Vendor::Discord.profile().fences(Fences::Bare);
    assert!(discord.cut_with(&post("t", code), &bare).is_ok());
}

#[test]
fn the_target_s_limits_hold_whatever_the_profile_says() {
    use lunarlight_markdown::chat::LastResort;
    let wide = lunarlight_markdown::Limits::default().bytes(1 << 20);
    // The Markdown is read within the target's limits.
    let narrow =
        slack().limits(Limits::new().markdown(lunarlight_markdown::Limits::default().bytes(4)));
    let profile = Vendor::Slack.profile().limits(wide);
    let error = narrow
        .cut_with(&post("t", "a long text"), &profile)
        .unwrap_err();
    assert_eq!(error.reason(), Kind::Markdown);
    // A piece no message holds is refused, as the target's limits say.
    let tight = slack().limits(Limits::new().first(1).rest(1));
    let cutting = Vendor::Slack.profile().last_resort(LastResort::Cut);
    let error = tight
        .cut_with(&post("t", "e\u{301}"), &cutting)
        .unwrap_err();
    assert_eq!(error.reason(), Kind::TooNarrow);
    // The messages are at most as many as the limits allow.
    let markdown = ["a"; 4].join("\n\n");
    let parted = slack().limits(Limits::new().rest(1).first(1).parts(3));
    let error = parted
        .cut_with(
            &post("t", &markdown),
            &Vendor::Slack.profile().length(Measure::Chars, 9),
        )
        .unwrap_err();
    assert_eq!(error.reason(), Kind::TooManyParts);
    let many = ["a"; MOST_PARTS + 1].join("\n\n");
    let error = slack()
        .limits(Limits::new().rest(1).first(1))
        .cut_with(&post("t", &many), &Vendor::Slack.profile())
        .unwrap_err();
    assert_eq!(error.sizes(), Some((MOST_PARTS + 1, MOST_PARTS)));
}
