use std::cell::Cell;

use lunarlight_testkit::Seeded;

use super::*;
use crate::chat::examples::{all, backslash, html, piped, plain};
use crate::chat::inert::check as inert;
use crate::chat::{Fences, Measure};

fn room(profile: Profile, first: usize, rest: usize) -> Profile {
    profile.length(Measure::Chars, rest).first(first)
}

fn bodies(parts: &[Message]) -> Vec<&str> {
    parts.iter().map(Message::body).collect()
}

fn cut(markdown: &str, profile: &Profile) -> Vec<String> {
    let parts = profile.chunk(markdown).unwrap();
    for (index, part) in parts.iter().enumerate() {
        let limit = if index == 0 {
            profile.first
        } else {
            profile.rest
        };
        assert!(
            part.size(profile.measure) <= limit,
            "part {index} of {markdown:?}: {part:?}"
        );
        assert_eq!(inert(part, profile), Ok(()), "part {index} of {markdown:?}");
    }
    parts.into_iter().map(|part| part.body).collect()
}

#[test]
fn a_text_that_fits_is_one_part() {
    assert_eq!(cut("one\n\ntwo", &room(plain(), 100, 100)), ["one\n\ntwo"]);
}

#[test]
fn an_empty_text_is_one_empty_part() {
    assert_eq!(cut("", &room(plain(), 100, 100)), [""]);
    assert_eq!(cut("  \n\n ", &room(plain(), 100, 100)), [""]);
    assert_eq!(
        html().chunk("[r]: https://x.example").unwrap(),
        [Message {
            body: String::new(),
            html: Some(String::new())
        }]
    );
}

#[test]
fn blocks_are_packed_into_parts_with_the_first_part_roomier() {
    let markdown = "aaaa\n\nbbbb\n\ncccc\n\ndddd";
    assert_eq!(
        cut(markdown, &room(plain(), 10, 4)),
        ["aaaa\n\nbbbb", "cccc", "dddd"]
    );
    assert_eq!(
        cut(markdown, &room(plain(), 4, 10)),
        ["aaaa", "bbbb\n\ncccc", "dddd"]
    );
}

#[test]
fn a_long_paragraph_is_cut_at_lines_then_words() {
    assert_eq!(
        cut("one two three\nfour five six", &room(plain(), 13, 13)),
        ["one two three", "four five six"]
    );
    assert_eq!(
        cut("one two three", &room(plain(), 7, 7)),
        ["one two", "three"]
    );
    assert_eq!(
        cut("aaaa bbbb cccc dddd", &room(plain(), 4, 4)),
        ["aaaa", "bbbb", "cccc", "dddd"]
    );
    assert_eq!(cut("a  b", &room(plain(), 2, 2)), ["a", "b"]);
}

#[test]
fn the_end_of_a_mark_is_no_place_between_blocks() {
    // The words pack past the emphasis, which a cut between blocks would
    // end a part at.
    assert_eq!(cut("*a* b c d", &room(backslash(), 7, 7)), ["*a* b c", "d"]);
    assert_eq!(cut("a *b* c d e", &room(plain(), 7, 7)), ["a b c d", "e"]);
}

#[test]
fn a_long_word_is_cut_between_graphemes_and_never_inside_one() {
    let family = "👨\u{200d}👩\u{200d}👧";
    let markdown = format!("{family}{family}{family}");
    assert_eq!(
        cut(&markdown, &room(plain(), 5, 5)),
        [family, family, family]
    );
    let accented = "e\u{301}".repeat(4);
    let parts = cut(&accented, &room(plain(), 3, 3));
    assert_eq!(parts, ["e\u{301}", "e\u{301}", "e\u{301}", "e\u{301}"]);
}

#[test]
fn a_grapheme_longer_than_a_part_is_refused_rather_than_split() {
    let cluster = format!("ok\n\ne{}", "\u{301}".repeat(9));
    let error = room(plain(), 4, 4).chunk(&cluster).unwrap_err();
    assert_eq!(error.reason(), Kind::TooNarrow { limit: Some(4) });
    assert_eq!((error.at(), error.line()), (4, 3));
    let error = room(plain(), 9, 1).chunk("a\u{301}").unwrap_err();
    assert_eq!(error.reason(), Kind::TooNarrow { limit: Some(1) });
    assert_eq!(
        room(plain(), 0, 0).chunk("a").unwrap_err().reason(),
        Kind::TooNarrow { limit: Some(0) }
    );
}

#[test]
fn a_link_is_never_cut() {
    let markdown = "see [the notes](https://example.org/n) now";
    assert_eq!(
        cut(markdown, &room(plain(), 34, 34)),
        ["see", "the notes (https://example.org/n)", "now"]
    );
    let error = room(plain(), 20, 20).chunk(markdown).unwrap_err();
    assert_eq!(error.reason(), Kind::TooNarrow { limit: Some(20) });
}

#[test]
fn a_cut_may_fall_right_after_a_link() {
    assert_eq!(
        cut("[ab](https://x.example)cd", &room(plain(), 22, 22)),
        ["ab (https://x.example)", "cd"]
    );
}

#[test]
fn a_cut_may_fall_right_before_a_link() {
    assert_eq!(
        cut("ab[cd](https://x.example)", &room(plain(), 22, 22)),
        ["ab", "cd (https://x.example)"]
    );
}

#[test]
fn a_place_is_kept_at_either_edge_of_a_link_and_not_within_one() {
    let kept = |links: &[(usize, usize)]| -> Vec<usize> {
        outside(1..=9, links.iter().copied()).collect()
    };
    assert_eq!(kept(&[]), [1, 2, 3, 4, 5, 6, 7, 8, 9]);
    assert_eq!(kept(&[(2, 5)]), [1, 2, 5, 6, 7, 8, 9]);
    assert_eq!(kept(&[(0, 3), (3, 5), (7, 9)]), [3, 5, 6, 7, 9]);
    // Several links end before one place, and one of no text holds none.
    assert_eq!(
        kept(&[(0, 0), (0, 1), (4, 4), (6, 9)]),
        [1, 2, 3, 4, 5, 6, 9]
    );
}

#[test]
fn each_link_and_each_place_of_a_line_is_walked_once() {
    for count in [100_usize, 400] {
        let steps = Cell::new(0_usize);
        let step = || steps.set(steps.get() + 1);
        let links = (0..count).map(|link| (link * 10 + 2, link * 10 + 8));
        let kept = outside(
            (1..=count * 10).inspect(|_| step()),
            links.inspect(|_| step()),
        )
        .count();
        // Of ten places, the five between a link's edges are left out.
        assert_eq!(kept, count * 5);
        assert_eq!(steps.get(), count * 10 + count, "{count} links");
    }
}

#[test]
fn a_line_of_links_alone_is_cut_between_them() {
    let line = "see https://example.org/a_b?c=1&d=2 ".repeat(200);
    let parts = cut(&line, &room(piped(), 120, 120));
    let links: usize = parts
        .iter()
        .map(|part| {
            part.matches("<https://example.org/a_b?c=1&amp;d=2>")
                .count()
        })
        .sum();
    assert_eq!(links, 200);
}

#[test]
fn what_is_measured_of_a_line_of_links_grows_as_the_line_does() {
    let measured = |links: usize| {
        let bytes = Cell::new(0_usize);
        let line = "see https://example.org/a_b?c=1&d=2 ".repeat(links);
        let parts = piped()
            .chunk_fitting(&line, |message, _| {
                bytes.set(bytes.get() + message.body.len());
                message.body.len() <= 120
            })
            .unwrap();
        assert!(parts.len() >= links / 3, "{} parts", parts.len());
        bytes.get()
    };
    let (short, long) = (measured(100), measured(400));
    assert!(long <= short * 5, "{short} bytes, then {long}");
}

#[test]
fn an_empty_item_goes_with_the_item_after_it() {
    assert_eq!(
        cut("- aaaa\n-\n- bbbb", &room(plain(), 9, 9)),
        ["- aaaa", "- \n- bbbb"]
    );
}

#[test]
fn a_cut_between_blocks_leaves_something_shown_on_each_side() {
    let kept = |cuts: &[usize], leaves: &[bool]| showing(cuts, leaves.iter().copied());
    let nothing: [usize; 0] = [];
    assert_eq!(kept(&[1, 2], &[true, true, true]), [1, 2]);
    // Two steps that show before a cut are as good as one.
    assert_eq!(kept(&[2], &[true, true, true]), [2]);
    // A step shows at the place itself, which is after the cut.
    assert_eq!(kept(&[1], &[false, true]), nothing);
    // What shows nothing goes with what is after it, or, at the end, before.
    assert_eq!(kept(&[1, 2, 3], &[true, false, false, true]), [1]);
    assert_eq!(kept(&[1, 2], &[true, true, false]), [1]);
    assert_eq!(kept(&[1], &[true, false]), nothing);
    assert_eq!(kept(&[], &[true, true]), nothing);
}

#[test]
fn each_step_of_a_list_of_empty_items_is_walked_once() {
    for count in [100_usize, 400] {
        let steps = Cell::new(0_usize);
        let cuts: Vec<usize> = (1..count).collect();
        let leaves = (0..count).map(|at| {
            steps.set(steps.get() + 1);
            at + 1 == count
        });
        assert_eq!(showing(&cuts, leaves), Vec::<usize>::new());
        assert_eq!(steps.get(), count);
    }
}

#[test]
fn inline_code_cut_in_two_is_code_on_both_sides() {
    assert_eq!(
        cut("`aaaa bbbb`", &room(backslash(), 8, 8)),
        ["`aaaa `", "`bbbb`"]
    );
}

#[test]
fn text_after_a_code_block_is_trimmed_where_a_part_ends() {
    assert_eq!(
        cut(
            "```\nc\n```\n\n**aaaa bbbb cccc dddd**",
            &room(backslash(), 20, 20)
        ),
        ["```\nc\n```\n\n**aaaa**", "**bbbb cccc dddd**"]
    );
}

#[test]
fn the_end_of_a_mark_is_no_block_s_end() {
    assert_eq!(
        cut("**aaaa**bbbb cccc", &room(plain(), 8, 8)),
        ["aaaabbbb", "cccc"]
    );
}

#[test]
fn a_mark_cut_in_two_is_closed_and_opened_again() {
    assert_eq!(
        cut("**one two three four**", &room(backslash(), 13, 13)),
        ["**one two**", "**three**", "**four**"]
    );
    assert_eq!(
        cut("*a **b c** d*", &room(backslash(), 9, 9)),
        ["*a **b***", "***c** d*"]
    );
    assert_eq!(
        cut("# one two three", &room(backslash(), 9, 9)),
        ["# one two", "# three"]
    );
}

#[test]
fn a_list_or_quote_cut_in_two_is_opened_again_and_counts_on() {
    assert_eq!(
        cut("3. one\n4. two\n5. three", &room(plain(), 14, 14)),
        ["3. one\n4. two", "5. three"]
    );
    assert_eq!(
        cut("3. one\n4. two three", &room(plain(), 14, 14)),
        ["3. one", "4. two three"]
    );
    assert_eq!(
        cut("3. one\n4. two three four five", &room(plain(), 14, 14)),
        ["3. one\n4. two", "4. three four", "4. five"]
    );
    assert_eq!(
        cut("> aaaa\n>\n> bbbb", &room(plain(), 8, 8)),
        ["> aaaa", "> bbbb"]
    );
    assert_eq!(
        cut("- a\n  - b\n  - c", &room(plain(), 9, 9)),
        ["- a\n  - b", "- \n  - c"]
    );
    // A block that shows nothing is no part of its own: it goes with the
    // part before it.
    assert_eq!(
        cut("> aaaa\n>\n> bbbb\n>\n> #", &room(plain(), 8, 8)),
        ["> aaaa", "> bbbb"]
    );
}

#[test]
fn a_code_block_whose_opening_does_not_fit_loses_its_language() {
    let markdown = format!("```{}\nlet a = 1;\n```", "x".repeat(40));
    assert_eq!(
        cut(&markdown, &room(backslash(), 20, 20)),
        ["```\nlet a = 1;\n```"]
    );
}

#[test]
fn a_code_block_whose_opening_fits_only_with_no_code_loses_its_language() {
    let markdown = format!("```{}\nlet a = 1;\nlet b = 2;\n```", "x".repeat(21));
    let profile = room(html(), 64, 64);
    let parts = profile.chunk(&markdown).unwrap();
    assert_eq!(bodies(&parts), ["let a = 1;", "let b = 2;"]);
    assert_eq!(
        parts[0].html.as_deref(),
        Some("<pre><code>let a = 1;\n</code></pre>")
    );
    let markdown = format!("```{}\na\n<\n```", "x".repeat(18));
    assert_eq!(cut(&markdown, &profile), ["a\n<"]);
}

#[test]
fn a_code_block_cut_in_two_is_fenced_on_both_sides() {
    let markdown = "```rust\nlet a = 1;\nlet b = 2;\n```";
    assert_eq!(
        cut(markdown, &room(backslash(), 24, 24)),
        ["```rust\nlet a = 1;\n```", "```rust\nlet b = 2;\n```"]
    );
}

#[test]
fn an_unclosed_code_block_is_closed_where_it_is_cut() {
    let markdown = "~~~\nlet a = 1;\nlet b = 2;";
    assert_eq!(
        cut(markdown, &room(backslash(), 18, 18)),
        ["```\nlet a = 1;\n```", "```\nlet b = 2;\n```"]
    );
}

#[test]
fn backticks_cut_apart_are_still_broken_where_they_meet() {
    let profile = room(backslash().fences(Fences::Bare), 40, 40);
    let markdown = "```\na``\n``b\n```";
    assert_eq!(
        cut(markdown, &profile),
        ["```\na`\u{200B}`\n`\u{200B}`b\n```"]
    );
}

#[test]
fn a_block_with_markup_inside_stays_whole() {
    assert_eq!(
        cut(
            "some **bold** text\n\n- one\n- *two*",
            &room(backslash(), 20, 20)
        ),
        ["some **bold** text", "- one\n- *two*"]
    );
}

#[test]
fn a_rule_between_blocks_is_a_block_of_its_own() {
    assert_eq!(
        cut("aaaa\n\n---\n\nbbbb", &room(plain(), 4, 4)),
        ["aaaa", "───", "bbbb"]
    );
}

#[test]
fn html_parts_are_measured_with_their_html() {
    let profile = html().length(Measure::Bytes, 20);
    let parts = profile.chunk("one\n\ntwo").unwrap();
    assert_eq!(bodies(&parts), ["one", "two"]);
    assert_eq!(parts[0].html.as_deref(), Some("<p>one</p>"));
}

#[test]
fn spaces_at_the_edges_of_a_part_are_left_out() {
    let spaces = "\u{3000}".repeat(5);
    assert_eq!(
        cut(&format!("aaaa{spaces}bbbb"), &room(piped(), 4, 4)),
        ["aaaa", "bbbb"]
    );
    assert_eq!(cut("a  \nb", &room(backslash(), 1, 1)), ["a", "b"]);
    assert_eq!(
        cut("**a  \nb**", &room(backslash(), 5, 5)),
        ["**a**", "**b**"]
    );
    let code = "```\n  a\n  b\n```";
    assert_eq!(
        cut(code, &room(backslash(), 11, 11)),
        ["```\n  a\n```", "```\n  b\n```"]
    );
}

#[test]
fn a_paragraph_that_only_looks_like_a_fence_is_cut_as_a_paragraph() {
    let text = "```~\u{f}~~ea href=\u{b}`\n\0a->>\t   =\0\0\0\\F\0\u{f}\0\x30\0~";
    cut(text, &room(html(), 68, 108));
}

#[test]
fn the_longest_count_that_fits_is_found_whatever_the_count() {
    for fitting in 0..=9 {
        assert_eq!(longest(9, &|count| count <= fitting), fitting);
    }
    assert_eq!(longest(0, &|_| false), 0);
}

#[test]
fn the_longest_count_is_found_in_tries_logarithmic_in_the_count() {
    for available in [1, 9, 1_000, 1 << 40] {
        for fitting in [0, 1, available / 3, available - 1, available] {
            let tries = Cell::new(0);
            let found = longest(available, &|count| {
                tries.set(tries.get() + 1);
                count <= fitting
            });
            assert_eq!(found, fitting);
            let bits = available.bit_width();
            assert!(
                tries.get() <= 2 * bits + 1,
                "{available} {fitting}: {}",
                tries.get()
            );
        }
    }
}

#[test]
fn a_long_body_on_one_line_is_cut_without_a_part_past_its_limit() {
    for body in [
        "x".repeat(32_768),
        "word ".repeat(6_554),
        "> a\n".repeat(4_000),
    ] {
        let parts = backslash()
            .length(Measure::Chars, 2_000)
            .chunk(&body)
            .unwrap();
        assert!(parts.iter().all(|part| part.body.chars().count() <= 2_000));
        assert!(parts.len() >= body.len() / 2_000);
    }
}

/// Paragraphs of words, from `seed`.
fn paragraphs(seed: &mut Seeded) -> Vec<Vec<String>> {
    let count = |seed: &mut Seeded, most: u64| {
        usize::try_from(seed.number().checked_rem(most).unwrap().saturating_add(1)).unwrap()
    };
    (0..count(seed, 7))
        .map(|_| {
            (0..count(seed, 29))
                .map(|_| "abcdefghijkl".get(..count(seed, 12)).unwrap().to_owned())
                .collect()
        })
        .collect()
}

#[test]
fn no_part_passes_its_limit_and_no_word_is_lost() {
    let mut seed = Seeded::new(0x9E37_79B9_7F4A_7C15);
    for _ in 0..300 {
        let paragraphs = paragraphs(&mut seed);
        let first = usize::try_from(seed.number() % 188 + 12).unwrap();
        let rest = usize::try_from(seed.number() % 188 + 12).unwrap();
        let markdown = paragraphs
            .iter()
            .map(|words| words.join(" "))
            .collect::<Vec<_>>()
            .join("\n\n");
        let parts = cut(&markdown, &room(plain(), first, rest));
        let words: Vec<&str> = parts
            .iter()
            .flat_map(|part| part.split_whitespace())
            .collect();
        let expected: Vec<&str> = paragraphs.iter().flatten().map(String::as_str).collect();
        assert_eq!(words, expected);
    }
}

#[test]
fn every_part_of_a_cut_code_block_is_fenced() {
    let mut seed = Seeded::new(0x1234_5678_9ABC_DEF1);
    for _ in 0..200 {
        let next = |seed: &mut Seeded| seed.number();
        let lines: Vec<String> = (0..=(next(&mut seed) % 39))
            .map(|_| {
                "ab cd ef gh ij kl mn op qr st"
                    .repeat(1 + usize::try_from(next(&mut seed) % 3).unwrap())
            })
            .collect();
        let limit = usize::try_from(next(&mut seed) % 260 + 40).unwrap();
        let markdown = format!("```\n{}\n```", lines.join("\n"));
        for part in cut(&markdown, &room(backslash(), limit, limit)) {
            assert!(
                part.starts_with("```\n") && part.ends_with("\n```"),
                "{part:?}"
            );
        }
    }
}

#[test]
fn hostile_texts_are_cut_into_inert_parts_that_fit_and_keep_every_grapheme_whole() {
    let mut seed = Seeded::new(0x0DDB_1A5E_5BAD_5EED);
    for _ in 0..400 {
        let markdown = crate::chat::tests::hostile(&mut seed, 16);
        let limit = usize::try_from(seed.number() % 64 + 24).unwrap();
        for profile in all() {
            let profile = room(profile, limit, limit);
            match profile.chunk(&markdown) {
                Ok(parts) => {
                    for part in &parts {
                        assert!(part.size(Measure::Chars) <= limit, "{markdown:?} {part:?}");
                        assert_eq!(inert(part, &profile), Ok(()), "{markdown:?}");
                        let body = part.body.trim();
                        assert!(
                            !body.starts_with(['\u{301}', '\u{200D}']),
                            "{markdown:?} {body:?}"
                        );
                        assert!(!body.ends_with('\u{200D}'), "{markdown:?} {body:?}");
                    }
                }
                Err(error) => assert_eq!(error.reason(), Kind::TooNarrow { limit: Some(limit) }),
            }
        }
    }
}

/// A test that holds a part to `first` bytes of its body written in a
/// request, and a later part to `rest`.
fn requested(first: usize, rest: usize) -> impl Fn(&Message, Part) -> bool {
    move |message, part| {
        let request = format!("{{\"content\":\"{}\"}}", message.body.replace('\n', "\\n"));
        request.len()
            <= match part {
                Part::First => first,
                Part::Later => rest,
            }
    }
}

#[test]
fn a_caller_s_test_says_what_fits_in_place_of_the_lengths() {
    // The request adds 14 bytes, and each line end one more.
    let profile = room(plain(), 1, 1);
    let parts = profile
        .chunk_fitting("aaaa\n\nbbbb\n\ncccc", requested(26, 18))
        .unwrap();
    assert_eq!(bodies(&parts), ["aaaa\n\nbbbb", "cccc"]);
    let parts = profile
        .chunk_fitting("aaaa\n\nbbbb\n\ncccc", requested(18, 26))
        .unwrap();
    assert_eq!(bodies(&parts), ["aaaa", "bbbb\n\ncccc"]);
}

#[test]
fn a_piece_never_cut_is_measured_as_either_part() {
    let asked = Cell::new((0_usize, 0_usize));
    let counting = |message: &Message, part: Part| {
        let (first, later) = asked.get();
        asked.set(match part {
            Part::First => (first + 1, later),
            Part::Later => (first, later + 1),
        });
        message.body.len() <= 4
    };
    let parts = plain().chunk_fitting("aaaa bbbb", counting).unwrap();
    assert_eq!(bodies(&parts), ["aaaa", "bbbb"]);
    let (first, later) = asked.get();
    assert!(first > 0 && later > 0, "{first} {later}");
    // A word too long for a later part is cut, and packed again as the
    // first part holds it.
    let parts = plain()
        .chunk_fitting("aaaaaa aaaa", |message, part| {
            message.body.len() <= if part == Part::First { 6 } else { 3 }
        })
        .unwrap();
    assert_eq!(bodies(&parts), ["aaaaaa", "aaa", "a"]);
}

#[test]
fn a_piece_no_part_holds_is_refused_with_no_limit() {
    let error = plain()
        .chunk_fitting("see [it](https://example.org/n)", requested(20, 20))
        .unwrap_err();
    assert_eq!(error.reason(), Kind::TooNarrow { limit: None });
    assert_eq!(error.kind(), "too_narrow");
}

#[test]
fn the_profile_s_own_test_is_its_lengths() {
    let profile = room(plain(), 6, 4);
    let message = |body: &str| Message {
        body: body.to_owned(),
        html: None,
    };
    assert!(profile.fits(&message("aaaaaa"), Part::First));
    assert!(!profile.fits(&message("aaaaaaa"), Part::First));
    assert!(profile.fits(&message("aaaa"), Part::Later));
    assert!(!profile.fits(&message("aaaaa"), Part::Later));
    let markdown = "aaaa bbbb cccc dddd eeee";
    assert_eq!(
        profile.chunk(markdown).unwrap(),
        profile
            .chunk_fitting(markdown, |message, part| profile.fits(message, part))
            .unwrap()
    );
}

fn cut_anyway(markdown: &str, profile: &Profile) -> Vec<String> {
    let profile = profile.last_resort(LastResort::Cut);
    let parts = profile.chunk(markdown).unwrap();
    for (index, part) in parts.iter().enumerate() {
        assert_eq!(
            inert(part, &profile),
            Ok(()),
            "part {index} of {markdown:?}"
        );
    }
    parts.into_iter().map(|part| part.body).collect()
}

/// A paragraph that holds `character` alone, as a last resort writes one
/// that no part holds.
fn alone(profile: &Profile, character: char) -> Message {
    let paragraph = [Open {
        tag: Tag::Paragraph,
        items: 0,
    }];
    let text = [Event::Text(character.to_string())];
    render(profile, &paragraph, text.iter(), &paragraph)
}

#[test]
fn a_link_no_part_holds_is_written_as_its_text_and_its_target() {
    let markdown = "see [the notes](https://example.org/n) now";
    assert_eq!(
        cut_anyway(markdown, &room(plain(), 21, 21)),
        ["see the notes", "https://example.org/n", "now"]
    );
    // A target longer than a part is cut as any text is, and a link whose
    // text is its target is written once.
    assert_eq!(
        cut_anyway("<https://example.org/n>", &room(plain(), 12, 12)),
        ["https://exam", "ple.org/n"]
    );
    assert_eq!(
        cut_anyway("![](https://x.example/a)", &room(backslash(), 12, 12)),
        ["https\\:\\/\\/x", "\\.example\\/a"]
    );
}

#[test]
fn a_piece_no_part_holds_is_written_without_what_is_open_around_it() {
    let family = "👨\u{200d}👩\u{200d}👧";
    assert_eq!(
        cut_anyway(&format!("**a {family} b**"), &room(backslash(), 5, 5)),
        ["**a**", family, "**b**"]
    );
    assert_eq!(
        cut_anyway(&format!("```rust\n{family}\n```"), &room(backslash(), 5, 5)),
        [family]
    );
    assert_eq!(
        cut_anyway(&format!("> a {family} b"), &room(plain(), 5, 5)),
        ["> a", family, "> b"]
    );
    assert_eq!(
        cut_anyway(&format!("3. a\n4. {family}\n5. b"), &room(plain(), 5, 5)),
        ["3. a", family, "5. b"]
    );
    assert_eq!(cut_anyway("`ab`", &room(backslash(), 2, 2)), ["ab"]);
    assert_eq!(
        cut_anyway("a\n\n---\n\nb", &room(plain(), 1, 1)),
        ["a", "b"]
    );
}

#[test]
fn a_grapheme_no_part_holds_is_cut_between_its_characters() {
    assert_eq!(
        cut_anyway("👨\u{200d}👩\u{200d}👧", &room(plain(), 3, 3)),
        ["👨\u{200d}👩", "\u{200d}👧"]
    );
    let error = room(plain(), 3, 3)
        .chunk("👨\u{200d}👩\u{200d}👧")
        .unwrap_err();
    assert_eq!(error.reason(), Kind::TooNarrow { limit: Some(3) });
}

#[test]
fn a_character_no_part_holds_is_a_part_of_its_own() {
    assert_eq!(
        cut_anyway("a*b", &room(backslash(), 1, 1)),
        ["a", "\\*", "b"]
    );
    assert_eq!(cut_anyway("@", &room(plain(), 1, 1)), ["@\u{200B}"]);
    let parts = room(plain(), 0, 0)
        .last_resort(LastResort::Cut)
        .chunk_fitting("ab", |_, _| false)
        .unwrap();
    assert_eq!(bodies(&parts), ["a", "b"]);
}

#[test]
fn under_the_last_resort_every_part_fits_but_a_character_of_its_own() {
    let mut seed = Seeded::new(0x5EED_1A57_2E50_2777);
    for _ in 0..300 {
        let markdown = crate::chat::tests::hostile(&mut seed, 16);
        let limit = usize::try_from(seed.number() % 24).unwrap();
        for profile in all() {
            let profile = room(profile, limit, limit).last_resort(LastResort::Cut);
            let Ok(parts) = profile.chunk(&markdown) else {
                assert!(profile.convert(&markdown).is_err(), "{markdown:?}");
                continue;
            };
            assert_ne!(parts.len(), 0);
            // What the text shows, its references read and its targets
            // encoded, holds each character a part may hold alone.
            let blocks = events::read(&markdown, &profile).unwrap();
            let shows: String = blocks
                .iter()
                .flat_map(|block| &block.events)
                .map(|event| match event {
                    Event::Start(Tag::Link(url)) => url.as_str(),
                    event => shown(event),
                })
                .collect();
            for part in &parts {
                assert_eq!(inert(part, &profile), Ok(()), "{markdown:?}");
                let fits = part.size(profile.measure) <= limit;
                let one = || shows.chars().any(|c| alone(&profile, c) == *part);
                assert!(fits || one(), "{markdown:?} {limit} {part:?}");
            }
        }
    }
}

/// A link of no text is written as its target, after the space before it:
/// the space is not at the end of the part, nor written twice where the
/// link is written as text. The first is what was found.
#[test]
fn a_link_of_no_text_keeps_one_space_before_it() {
    let markdown = "a [](https://example.org/n)";
    assert_eq!(
        cut_anyway(markdown, &room(plain(), 24, 24)),
        ["a https://example.org/n"]
    );
    assert_eq!(
        cut_anyway(markdown, &room(plain(), 20, 20)),
        ["a https://example.or", "g/n"]
    );
    assert_eq!(
        cut_anyway(markdown, &room(piped(), 26, 26)),
        ["a <https://example.org/n>"]
    );
    assert_eq!(
        cut_anyway("a\n[](https://example.org/n)", &room(plain(), 23, 23)),
        ["a\nhttps://example.org/n"]
    );
}

/// After a hard break, or where the link is the first thing in its piece,
/// nothing goes before its target: the break already ends the line, and a
/// space at the start would be the first thing on it. In bold, the space
/// that comes before the bold text is the only one.
#[test]
fn a_link_of_no_text_after_a_break_or_a_mark_gains_no_space() {
    for markdown in [
        "a\\\n[](https://example.org/n)",
        "a  \n[](https://example.org/n)",
    ] {
        assert_eq!(
            cut_anyway(markdown, &room(plain(), 12, 12)),
            ["a\nhttps://ex", "ample.org/n"],
            "{markdown:?}"
        );
    }
    assert_eq!(
        cut_anyway("a **[](https://example.org/n)** b", &room(plain(), 12, 12)),
        ["a https://ex", "ample.org/n", "b"]
    );
    assert_eq!(
        cut_anyway("[](https://example.org/n) b", &room(plain(), 12, 12)),
        ["https://exam", "ple.org/n b"]
    );
}

/// A link that starts a part is no edge of it: where the profile writes the
/// target as the link's text, the space after a link of no text is kept.
#[test]
fn a_link_of_no_text_that_starts_a_part_keeps_the_space_after_it() {
    let shown = crate::chat::examples::shown();
    let markdown = "abc **[](https://x.org/n)** b";
    assert_eq!(
        cut_anyway(markdown, &room(shown, 41, 41)),
        ["abc", "[https\\:\\/\\/x\\.org\\/n](https://x.org/n) b"]
    );
    assert_eq!(
        cut_anyway(markdown, &room(shown, 40, 40)),
        ["abc", "[https\\:\\/\\/x\\.org\\/n](https://x.org/n)", "b"]
    );
}

#[test]
fn a_cut_before_the_first_step_leaves_the_piece_whole() {
    let piece = Piece {
        before: Vec::new(),
        events: vec![Event::Text("word".to_owned())],
        after: Vec::new(),
        at: 0,
        joins: Vec::new(),
    };
    assert_eq!(at_text(&piece, &[0]), std::slice::from_ref(&piece));
    assert_eq!(
        apart(&piece, &[Place::default()]),
        std::slice::from_ref(&piece)
    );
    assert_eq!(places(&piece, Level::Characters), [1, 2, 3]);
    assert_eq!(at_text(&piece, &[2]).len(), 2);
}

/// What `chunk` answers where each piece that does not fit is cut at every
/// place of the coarsest level that splits it, and each piece that fits is
/// a unit of its own in packing: what cutting lazily is to answer too.
fn eager(profile: &Profile, markdown: &str, test: Fits<'_>) -> Result<Vec<Message>, Error> {
    let blocks = events::read(markdown, profile)?;
    let fits = |piece: &Piece| {
        let message = render(profile, &piece.before, piece.events.iter(), &piece.after);
        anywhere(test, &message)
    };
    let mut units = Vec::new();
    let mut pending: Vec<Piece> = blocks
        .into_iter()
        .rev()
        .map(|block| Piece {
            before: Vec::new(),
            events: block.events,
            after: Vec::new(),
            at: block.at,
            joins: Vec::new(),
        })
        .collect();
    while let Some(mut piece) = pending.pop() {
        if fits(&piece) {
            units.push(piece);
            continue;
        }
        if unlabelled(profile, &mut piece, test) {
            pending.push(piece);
            continue;
        }
        let finer = LEVELS
            .into_iter()
            .map(|level| apart(&piece, &cut(&piece, level)))
            .find(|finer| finer.len() > 1);
        if let Some(finer) = finer {
            pending.extend(finer.into_iter().rev());
        } else if profile.last == LastResort::Cut {
            match last_resort(&piece) {
                Some(resorted) => pending.extend(resorted.into_iter().rev()),
                None => units.push(piece),
            }
        } else {
            return Err(Error::new(
                Kind::TooNarrow { limit: None },
                markdown,
                piece.at,
            ));
        }
    }
    let mut parts = pack(profile, units, test);
    if parts.is_empty() {
        parts.push(crate::chat::write(profile, std::iter::empty()));
    }
    Ok(parts)
}

/// Holds what `chunk` answers for `markdown` to what [`eager`] does.
fn as_eager(profile: &Profile, markdown: &str, test: Fits<'_>) {
    let lazy = chunk(profile, markdown, test, None);
    let eager = eager(profile, markdown, test);
    match (lazy, eager) {
        (Ok(lazy), Ok(eager)) => assert_eq!(lazy, eager, "{markdown:?}"),
        (Err(lazy), Err(eager)) => assert_eq!(lazy.at(), eager.at(), "{markdown:?}"),
        (lazy, eager) => panic!("{markdown:?}: {lazy:?} against {eager:?}"),
    }
}

#[test]
fn a_lazy_cut_answers_as_a_cut_at_every_place_does() {
    let mut seed = Seeded::new(0x5EED_CAFE_F00D_0001);
    for _ in 0..200 {
        let paragraphs = paragraphs(&mut seed);
        let first = usize::try_from(seed.number() % 120 + 8).unwrap();
        let rest = usize::try_from(seed.number() % 120 + 8).unwrap();
        let quoted = seed.number() % 2 == 0;
        let markdown = paragraphs
            .iter()
            .map(|words| {
                let line = words.join(if quoted { "\n" } else { " " });
                if quoted { format!("> - {line}") } else { line }
            })
            .collect::<Vec<_>>()
            .join("\n\n");
        for profile in all() {
            for last in [LastResort::Refuse, LastResort::Cut] {
                let profile = room(profile, first, rest).last_resort(last);
                as_eager(&profile, &markdown, &|message, part| {
                    profile.fits(message, part)
                });
            }
        }
    }
}

#[test]
fn a_lazy_cut_of_a_hostile_text_answers_as_a_cut_at_every_place_does() {
    let mut seed = Seeded::new(0x0DDB_1A5E_5BAD_0002);
    for _ in 0..200 {
        let markdown = crate::chat::tests::hostile(&mut seed, 16);
        let first = usize::try_from(seed.number() % 64 + 8).unwrap();
        let rest = usize::try_from(seed.number() % 64 + 8).unwrap();
        for profile in all() {
            for last in [LastResort::Refuse, LastResort::Cut] {
                let profile = room(profile, first, rest).last_resort(last);
                as_eager(&profile, &markdown, &|message, part| {
                    profile.fits(message, part)
                });
            }
        }
    }
}

#[test]
fn a_part_may_end_within_what_was_gathered_as_one() {
    // Each word fits by itself where a part is 9, and two together; the
    // first part, of 14, takes a word more than a run of two.
    let markdown = "aaaa bbbb cccc dddd eeee";
    let profile = room(plain(), 14, 9);
    assert_eq!(cut(markdown, &profile), ["aaaa bbbb cccc", "dddd eeee"]);
    as_eager(&profile, markdown, &|message, part| {
        profile.fits(message, part)
    });
    // A paragraph cut after one that fits whole: its first run goes with it.
    let markdown = "x\n\nwwww aaaa bbbb cccc dddd";
    as_eager(&profile, markdown, &|message, part| {
        profile.fits(message, part)
    });
}

#[test]
fn a_cut_in_a_run_is_counted_from_where_the_run_starts() {
    let piece = Piece {
        before: Vec::new(),
        events: vec![
            Event::Text("aaaa ".to_owned()),
            Event::Text("bbbb cccc dddd".to_owned()),
        ],
        after: Vec::new(),
        at: 0,
        joins: vec![
            Place { event: 1, byte: 0 },
            Place { event: 1, byte: 5 },
            Place { event: 1, byte: 10 },
        ],
    };
    let (head, tail) = split(&piece, 2);
    assert_eq!(
        head.events,
        [
            Event::Text("aaaa ".to_owned()),
            Event::Text("bbbb ".to_owned())
        ]
    );
    assert_eq!(head.joins, [Place { event: 1, byte: 0 }]);
    assert_eq!(tail.events, [Event::Text("cccc dddd".to_owned())]);
    assert_eq!(tail.joins, [Place { event: 0, byte: 5 }]);
    let (head, tail) = split(&tail, 1);
    assert_eq!(head.events, [Event::Text("cccc ".to_owned())]);
    assert_eq!(tail.events, [Event::Text("dddd".to_owned())]);
    assert!(head.joins.is_empty() && tail.joins.is_empty());
    assert_eq!(
        Place { event: 3, byte: 2 }.after(Place { event: 1, byte: 4 }),
        Place { event: 2, byte: 2 }
    );
}

#[test]
fn a_deep_quote_of_one_long_word_is_measured_far_less_than_once_a_grapheme() {
    let markdown = format!("{}{}", "> ".repeat(20), "a".repeat(20_000));
    let tries = Cell::new(0_usize);
    let parts = plain()
        .chunk_fitting(&markdown, |message, _| {
            tries.set(tries.get() + 1);
            message.body.chars().count() <= 400
        })
        .unwrap();
    let letters: usize = parts
        .iter()
        .map(|part| part.body.matches('a').count())
        .sum();
    assert_eq!(letters, 20_000);
    assert!(tries.get() < 20_000 / 2, "{} tries", tries.get());
}
