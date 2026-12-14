use std::fmt::Write as _;
use std::time::Duration;

use super::*;
use crate::Limits;

fn read(text: &str) -> Robots {
    Robots::read(text, Limits::new())
}

/// What `robots` says of each path for `agent`, as the name of each
/// verdict and whether it allows the path.
fn said(
    robots: &Robots,
    agent: &str,
    grouping: Grouping,
    paths: &[&str],
) -> Vec<(bool, &'static str)> {
    let agent = robots.agent(agent, grouping);
    paths
        .iter()
        .map(|path| {
            let verdict = agent.check(path);
            (verdict.allowed(), verdict.name())
        })
        .collect()
}

/// RFC 9309, section 5.1.
const SIMPLE: &str = "User-Agent: *\nDisallow: *.gif$\nDisallow: /example/\nAllow: /publications/\n\nUser-Agent: foobot\nDisallow:/\nAllow:/example/page.html\nAllow:/example/allowed.gif\n\nUser-Agent: barbot\nUser-Agent: bazbot\nDisallow: /example/page.html\n\nUser-Agent: quxbot\n\nEOF\n";

#[test]
fn rfc_9309_s_simple_example_is_read_as_it_says() {
    let robots = read(SIMPLE);
    assert!(robots.allows("foobot", "/example/page.html"));
    assert!(robots.allows("foobot", "/example/allowed.gif"));
    assert!(!robots.allows("foobot", "/example/other.html"));
    assert!(!robots.allows("foobot", "/"));
    assert!(!robots.allows("barbot", "/example/page.html"));
    assert!(!robots.allows("BazBot/2.0", "/example/page.html"));
    assert!(robots.allows("barbot", "/example/other.html"));
    // A group of its own with no rules lets quxbot fetch everything.
    assert!(robots.allows("quxbot", "/example/page.html"));
    assert!(robots.agent("quxbot", Grouping::Named).named());
    // Every other crawler is told what `*` is.
    assert!(!robots.allows("otherbot", "/example/x"));
    assert!(!robots.allows("otherbot", "/a/b.gif"));
    assert!(robots.allows("otherbot", "/publications/x"));
    assert!(robots.allows("otherbot", "/"));
    assert!(!robots.agent("otherbot", Grouping::Named).named());
}

#[test]
fn rfc_9309_s_longest_match_decides() {
    // Section 5.2.
    let robots =
        read("User-Agent: foobot\nAllow: /example/page/\nDisallow: /example/page/disallowed.gif\n");
    assert!(robots.allows("foobot", "/example/page/"));
    assert!(robots.allows("foobot", "/example/page/allowed.gif"));
    assert!(!robots.allows("foobot", "/example/page/disallowed.gif"));
}

#[test]
fn groups_that_name_one_crawler_are_merged() {
    // Section 2.2.1.
    let robots = read(
        "user-agent: ExampleBot\ndisallow: /foo\ndisallow: /bar\n\nuser-agent: ExampleBot\ndisallow: /baz\n",
    );
    for path in ["/foo", "/bar", "/baz"] {
        assert!(!robots.allows("ExampleBot", path), "{path}");
    }
    assert!(robots.allows("ExampleBot", "/qux"));
}

#[test]
fn a_tie_goes_to_allow_and_the_first_of_two_alike() {
    let robots = read("User-agent: *\nDisallow: /a\nAllow: /a\nDisallow: /b\nDisallow: /b\n");
    let agent = robots.agent("x", Grouping::Named);
    let verdict = agent.check("/a");
    assert!(verdict.allowed());
    assert_eq!(verdict.rule().map(Rule::line), Some(3));
    let verdict = agent.check("/b");
    assert!(!verdict.allowed());
    assert_eq!(verdict.rule().map(Rule::line), Some(4));
    // An allow that is shorter loses, and so does one written first.
    let robots = read("User-agent: *\nAllow: /shop\nDisallow: /shop/\n");
    assert!(!robots.allows("x", "/shop/cart"));
    assert!(robots.allows("x", "/shop"));
}

#[test]
fn the_most_octets_count_as_matched_with_their_wildcards() {
    // `/*.pdf$` is seven octets, so it outweighs `/files`.
    let robots = read("User-agent: *\nAllow: /files\nDisallow: /*.pdf$\n");
    assert!(!robots.allows("x", "/files/a.pdf"));
    assert!(robots.allows("x", "/files/a.pdf?y=1"));
    // A pattern is as long as it is encoded: `/é` is `/%C3%A9`.
    let robots = read("User-agent: *\nDisallow: /\u{e9}\nAllow: /%c3%a9x\n");
    assert!(!robots.allows("x", "/%C3%A9"));
    assert!(robots.allows("x", "/\u{e9}x"));
}

#[test]
fn the_rfc_s_named_group_is_all_a_named_crawler_is_told_unless_merged() {
    let text =
        "User-agent: friendly\nAllow: /recipes/\n\nUser-agent: *\nDisallow: /\nCrawl-delay: 9\n";
    let robots = read(text);
    assert_eq!(
        said(
            &robots,
            "Friendly/1.0",
            Grouping::Named,
            &["/recipes/x", "/private/x"]
        ),
        [(true, "matched"), (true, "unmatched")]
    );
    assert_eq!(
        said(
            &robots,
            "Friendly/1.0",
            Grouping::Merged,
            &["/recipes/x", "/private/x"]
        ),
        [(true, "matched"), (false, "matched")]
    );
    // A crawler no group names reads the `*` group either way.
    assert_eq!(
        said(&robots, "other", Grouping::Merged, &["/recipes/x"]),
        [(false, "matched")]
    );
    assert_eq!(
        robots.agent("friendly", Grouping::Named).crawl_delay(),
        None
    );
    assert_eq!(
        robots.agent("friendly", Grouping::Merged).crawl_delay(),
        Some(Duration::from_secs(9))
    );
    assert_eq!(Grouping::default(), Grouping::Named);
    assert_eq!(Grouping::Named.name(), "named");
    assert_eq!(Grouping::Merged.name(), "merged");
}

#[test]
fn a_product_token_is_read_case_blind_and_up_to_its_first_other_character() {
    assert_eq!(token("ExampleBot/1.0 (+https://example.com)"), "examplebot");
    assert_eq!(token("Example_Bot-2"), "example_bot-");
    assert_eq!(token("/1.0"), "");
    let robots = read("User-agent: examplebot/3.1\nDisallow: /\n\nUser-agent: /odd\nDisallow: /\n");
    assert!(!robots.allows("EXAMPLEBOT", "/x"));
    // A line that names no token names no crawler, and an empty agent is
    // named by none.
    assert!(!robots.agent("", Grouping::Named).named());
    assert!(robots.allows("", "/x"));
    // A token is matched whole, not as the start of another.
    assert!(robots.allows("example", "/x"));
    assert!(robots.allows("examplebotter", "/x"));
}

#[test]
fn a_run_of_user_agent_lines_is_one_group_and_a_rule_ends_it() {
    let robots =
        read("User-agent: a\n\nUser-agent: b\nDisallow: /x\nUser-agent: c\nDisallow: /y\n");
    assert!(!robots.allows("a", "/x"));
    assert!(!robots.allows("b", "/x"));
    assert!(robots.allows("b", "/y"));
    assert!(!robots.allows("c", "/y"));
    assert!(robots.allows("c", "/x"));
}

#[test]
fn a_crawl_delay_ends_a_run_and_a_sitemap_or_another_record_does_not() {
    let robots = read(
        "User-agent: rogerbot\nCrawl-delay: 30\n\nUser-agent: ahrefsbot\nCrawl-delay: 30\n\nUser-agent: *\nDisallow: /cart\n",
    );
    assert!(robots.allows("rogerbot", "/cart"));
    assert!(!robots.allows("other", "/cart"));
    assert_eq!(robots.agent("other", Grouping::Named).crawl_delay(), None);
    let robots = read(
        "User-agent: a\nSitemap: https://example.com/s.xml\nContent-Signal: search=yes\nUser-agent: b\nDisallow: /x\n",
    );
    assert!(!robots.allows("a", "/x"));
    assert_eq!(robots.sitemaps(), ["https://example.com/s.xml"]);
}

#[test]
fn a_rule_outside_every_group_is_not_read() {
    let robots = read("Disallow: /\nAllow: /x\nCrawl-delay: 4\nUser-agent: *\nDisallow: /y\n");
    assert!(robots.allows("x", "/a"));
    assert!(!robots.allows("x", "/y"));
    assert_eq!(robots.skipped(), 0);
    assert_eq!(robots.agent("x", Grouping::Named).crawl_delay(), None);
}

#[test]
fn an_empty_disallow_allows_and_still_makes_a_group() {
    let robots = read("User-agent: Googlebot\nDisallow:\n\nUser-agent: *\nDisallow: /\n");
    assert!(robots.allows("googlebot", "/"));
    assert!(!robots.allows("other", "/"));
    let robots = read("User-agent: *\nAllow:\nDisallow: /a\n");
    assert!(robots.allows("x", "/b"));
}

#[test]
fn comments_space_and_line_ends_are_read_as_the_rfc_writes_them() {
    let robots = read(
        "\u{feff}# a file\r\n USER-AGENT : * # all of them\rdisallow\t:\t/private # not this\n\nnot a record\nAllow /private/x\n",
    );
    assert!(!robots.allows("x", "/private/x"));
    assert!(robots.allows("x", "/public"));
    let rule = robots.agent("x", Grouping::Named).check("/private");
    assert_eq!(rule.rule().map(Rule::pattern), Some("/private"));
    assert_eq!(rule.rule().map(Rule::line), Some(3));
    assert_eq!(rule.rule().map(Rule::allows), Some(false));
}

#[test]
fn the_crawl_delay_is_read_to_the_millisecond_and_the_largest_holds() {
    assert_eq!(delay("10"), Some(10_000));
    assert_eq!(delay("0.5"), Some(500));
    assert_eq!(delay("1.2345"), Some(1234));
    assert_eq!(delay("2.05"), Some(2050));
    assert_eq!(delay("0"), Some(0));
    for refused in [
        "", "-1", "+1", "1.", ".5", "1.2.3", "5s", "1e3", " 1", "\u{661}",
    ] {
        assert_eq!(delay(refused), None, "{refused}");
    }
    assert_eq!(delay("999999999.25"), Some(999_999_999_250));
    assert_eq!(delay("1000000000.5"), Some(1_000_000_000_000));
    assert_eq!(
        delay("123456789012345678901234567890"),
        Some(1_000_000_000_000)
    );
    assert_eq!(delay("0000000000000000000005"), Some(5000));
    let robots = read(
        "User-agent: a\nCrawl-delay: 2\nCrawl-delay: 7\nCrawl-delay: x\n\nUser-agent: a\nCrawl-delay: 5\n",
    );
    assert_eq!(
        robots.agent("a", Grouping::Named).crawl_delay(),
        Some(Duration::from_secs(7))
    );
}

#[test]
fn the_status_of_the_answer_says_what_a_missing_file_means() {
    let disallowing = "User-agent: *\nDisallow: /\n";
    for status in [200, 204, 299] {
        let robots = Robots::answered(status, disallowing, Limits::new());
        assert_eq!(robots.availability(), Availability::Read, "{status}");
        assert!(!robots.allows("x", "/"));
    }
    for status in [300, 301, 399, 400, 403, 404, 410, 428, 430, 499] {
        let robots = Robots::answered(status, disallowing, Limits::new());
        assert_eq!(robots.availability(), Availability::Unavailable, "{status}");
        assert_eq!(
            said(&robots, "x", Grouping::Named, &["/"]),
            [(true, "unavailable")]
        );
    }
    for status in [0, 100, 199, 429, 500, 503, 599, 600, 999] {
        let robots = Robots::answered(status, "", Limits::new());
        assert_eq!(robots.availability(), Availability::Unreachable, "{status}");
        assert_eq!(
            said(&robots, "x", Grouping::Named, &["/robots.txt"]),
            [(false, "unreachable")]
        );
    }
    assert_eq!(
        Robots::unreachable().availability(),
        Availability::Unreachable
    );
    assert_eq!(
        Robots::unavailable().availability(),
        Availability::Unavailable
    );
    assert_eq!(Availability::Read.name(), "read");
    assert_eq!(Availability::Unavailable.name(), "unavailable");
    assert_eq!(Availability::Unreachable.name(), "unreachable");
}

#[test]
fn robots_txt_itself_is_always_allowed_and_an_empty_path_is_the_root() {
    let robots = read("User-agent: *\nDisallow: /\n");
    assert_eq!(
        said(
            &robots,
            "x",
            Grouping::Named,
            &["/robots.txt", "", "/robots.txt?x"]
        ),
        [(true, "robots_txt"), (false, "matched"), (false, "matched")]
    );
}

#[test]
fn a_text_past_its_bytes_is_read_to_its_last_whole_line() {
    let text = "User-agent: *\nDisallow: /admin\n";
    let cut = Robots::read(text, Limits::new().bytes(text.len() - 4));
    assert!(cut.cut());
    // The rule cut in two is not read as `Disallow: /ad`.
    assert!(cut.allows("x", "/admin"));
    assert!(cut.allows("x", "/ad"));
    let whole = Robots::read(text, Limits::new().bytes(text.len()));
    assert!(!whole.cut());
    assert!(!whole.allows("x", "/admin"));
    let none = Robots::read(text, Limits::new().bytes(5));
    assert!(none.cut());
    assert!(none.allows("x", "/admin"));
    // The byte order mark is not counted.
    let marked = Robots::read(&format!("\u{feff}{text}"), Limits::new().bytes(text.len()));
    assert!(!marked.cut());
    // A carriage return ends a line as well.
    let returned = Robots::read(
        "User-agent: *\rDisallow: /a\rDisallow: /b",
        Limits::new().bytes(27),
    );
    assert!(returned.cut());
    assert!(!returned.allows("x", "/a"));
    assert!(returned.allows("x", "/b"));
}

#[test]
fn a_rule_past_its_bounds_is_counted_and_not_read() {
    let limits = Limits::new().rules(2).rule_bytes(6).wildcards(1);
    let robots = Robots::read(
        "User-agent: *\nDisallow: /a\nDisallow: /toolong\nDisallow: /*b*\nDisallow: /\u{e9}\nDisallow: /c\nDisallow: /d\nDisallow: /e\n",
        limits,
    );
    // `/é` is `/%C3%A9`, seven bytes as it is matched.
    assert_eq!(robots.skipped(), 5);
    assert!(!robots.allows("x", "/a"));
    assert!(!robots.allows("x", "/c"));
    assert!(robots.allows("x", "/d"));
    assert!(robots.allows("x", "/toolong"));
    let exact = Robots::read("User-agent: *\nDisallow: /abcde\nDisallow: /*b\n", limits);
    assert_eq!(exact.skipped(), 0);
}

#[test]
fn a_path_past_its_bytes_is_disallowed() {
    let robots = Robots::read("User-agent: *\nAllow: /\n", Limits::new().path_bytes(4));
    assert_eq!(
        said(&robots, "x", Grouping::Named, &["/abc", "/abcd", "/\u{e9}"]),
        [(true, "matched"), (false, "too_long"), (false, "too_long")]
    );
    // The robots.txt is longer than the bound, and is still allowed; a path
    // far longer than the bound is refused as one just past it.
    let long = format!("/{}", "\u{e9}".repeat(100_000));
    assert_eq!(
        said(
            &robots,
            "x",
            Grouping::Named,
            &["/robots.txt", "/robots.txtx", &long]
        ),
        [
            (true, "robots_txt"),
            (false, "too_long"),
            (false, "too_long")
        ]
    );
    let none = Robots::read("User-agent: *\nAllow: /\n", Limits::new().path_bytes(0));
    assert_eq!(
        said(&none, "x", Grouping::Named, &["/robots.txt", "/"]),
        [(true, "robots_txt"), (false, "too_long")]
    );
}

#[test]
fn a_hostile_file_is_answered_within_its_steps_and_then_disallows() {
    // Within the caps, each rule makes the matcher try its last `*` from
    // every byte of the path, and the digits it ends in are never found:
    // some 3500 steps a rule, past a million for the file.
    const RULES: usize = 400;
    let rules = (0..RULES).fold(String::new(), |mut rules, n| {
        writeln!(
            rules,
            "Disallow: /{}{}{n}$",
            "a".repeat(250),
            "*a".repeat(8)
        )
        .unwrap();
        rules
    });
    let text = format!("User-agent: *\n{rules}");
    let path = format!("/{}", "a".repeat(1900));
    let robots = Robots::read(&text, Limits::new());
    assert_eq!(robots.skipped(), 0);
    assert_eq!(
        said(&robots, "x", Grouping::Named, &[path.as_str()]),
        [(false, "spent")]
    );
    // Each rule costs at most its length times the path's: counted, not
    // timed, the whole file within that bound is answered.
    let bound: usize = robots
        .rules
        .iter()
        .map(|rule| (rule.encoded.len() + 1) * (path.len() + 1))
        .sum();
    let unbounded = Robots::read(&text, Limits::new().steps(bound));
    assert_eq!(
        said(&unbounded, "x", Grouping::Named, &[path.as_str()]),
        [(true, "unmatched")]
    );
    // An honest question of the same file takes two steps a rule: the `/`,
    // and the byte after it that no rule has.
    let honest = Robots::read(&text, Limits::new().steps(RULES * 2));
    assert_eq!(
        said(&honest, "x", Grouping::Named, &["/b"]),
        [(true, "unmatched")]
    );
    let short = Robots::read(&text, Limits::new().steps(RULES * 2 - 1));
    assert_eq!(
        said(&short, "x", Grouping::Named, &["/b"]),
        [(false, "spent")]
    );
}

#[test]
fn the_steps_of_a_question_are_exactly_what_its_rules_take() {
    let text = "User-agent: *\nDisallow: /a\nAllow: /ab\n";
    // `/a` against `/ab`: two steps and one more to see the rule has
    // ended; `/ab` against `/ab`: three.
    let enough = Robots::read(text, Limits::new().steps(6));
    assert_eq!(
        said(&enough, "x", Grouping::Named, &["/ab"]),
        [(true, "matched")]
    );
    let short = Robots::read(text, Limits::new().steps(5));
    assert_eq!(
        said(&short, "x", Grouping::Named, &["/ab"]),
        [(false, "spent")]
    );
}

#[test]
fn each_verdict_says_whether_it_allows_and_its_name() {
    let robots = read("User-agent: *\nDisallow: /x\n");
    let agent = robots.agent("a", Grouping::Named);
    let matched = agent.check("/x");
    assert_eq!((matched.allowed(), matched.name()), (false, "matched"));
    let cases = [
        (Verdict::Unmatched, true, "unmatched"),
        (Verdict::RobotsTxt, true, "robots_txt"),
        (Verdict::Unavailable, true, "unavailable"),
        (Verdict::Unreachable, false, "unreachable"),
        (Verdict::TooLong, false, "too_long"),
        (Verdict::Spent, false, "spent"),
    ];
    for (verdict, allowed, name) in cases {
        assert_eq!((verdict.allowed(), verdict.name()), (allowed, name));
        assert_eq!(verdict.rule(), None);
    }
}

#[test]
fn the_sitemaps_are_kept_in_order_and_an_empty_one_is_none() {
    let robots = read(
        "Sitemap: https://a.example/1.xml\nsitemap:https://a.example/2.xml # two\nSitemap:\nUser-agent: *\nSitemap: /3.xml\n",
    );
    assert_eq!(
        robots.sitemaps(),
        [
            "https://a.example/1.xml",
            "https://a.example/2.xml",
            "/3.xml"
        ]
    );
}

#[test]
fn lines_end_at_either_line_end_or_both() {
    let split: Vec<&str> = lines("a\r\nb\rc\n\nd").collect();
    assert_eq!(split, ["a", "b", "c", "", "d"]);
    assert_eq!(lines("a\n").count(), 1);
    assert_eq!(lines("").count(), 0);
    assert_eq!(within("ab\ncd", 4), ("ab\n", true));
    assert_eq!(within("ab\ncd", 5), ("ab\ncd", false));
    assert_eq!(within("abcd", 2), ("", true));
}
