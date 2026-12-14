use super::*;

/// Whether `pattern` matches `path`, with steps to spare, and how many it
/// took.
fn matched(pattern: &str, path: &str) -> (bool, usize) {
    let mut left = usize::MAX;
    let answer = matches(
        &encoded(pattern, false, usize::MAX),
        encoded(path, true, usize::MAX).as_bytes(),
        &mut left,
    );
    (answer.unwrap(), usize::MAX.checked_sub(left).unwrap())
}

#[test]
fn rfc_9309_s_paths_are_encoded_as_its_table_writes_them() {
    // Section 2.2.2: each path, and what it is matched as.
    assert_eq!(
        encoded("/foo/bar?baz=quz", true, usize::MAX),
        "/foo/bar?baz=quz"
    );
    assert_eq!(
        encoded("/foo/bar/\u{30c4}", true, usize::MAX),
        "/foo/bar/%E3%83%84"
    );
    assert_eq!(
        encoded("/foo/bar/%E3%83%84", true, usize::MAX),
        "/foo/bar/%E3%83%84"
    );
    assert_eq!(
        encoded("/foo/bar/%62%61%7A", true, usize::MAX),
        "/foo/bar/baz"
    );
}

#[test]
fn an_encoding_is_written_in_capitals_and_a_lone_percent_is_kept() {
    assert_eq!(encoded("/a%2fb%c3%a9", false, usize::MAX), "/a%2Fb%C3%A9");
    assert_eq!(encoded("/100%", false, usize::MAX), "/100%");
    assert_eq!(encoded("/%zz%4", false, usize::MAX), "/%zz%4");
    assert_eq!(encoded("/%7e%2D%2e%5F", false, usize::MAX), "/~-._");
    assert_eq!(encoded("/%41%5a%30%39", false, usize::MAX), "/AZ09");
    assert_eq!(encoded("/%40%2F%20", false, usize::MAX), "/%40%2F%20");
}

#[test]
fn a_star_and_a_dollar_are_themselves_in_a_path_alone() {
    assert_eq!(encoded("/a*b$", true, usize::MAX), "/a%2Ab%24");
    assert_eq!(encoded("/a*b$", false, usize::MAX), "/a*b$");
    assert_eq!(encoded("/a$b$", false, usize::MAX), "/a%24b$");
    // Section 2.2.3: a rule writes them encoded to match them as they are.
    assert!(matched("/path/file-with-a-%24.html", "/path/file-with-a-$.html").0);
    assert!(matched("/path/foo-%2A.html", "/path/foo-*.html").0);
    assert!(!matched("/path/foo-%2A.html", "/path/foo-bar.html").0);
}

#[test]
fn an_encoding_stops_once_it_is_past_its_bound() {
    // It writes to the bound and one step past it, a start of the whole.
    assert_eq!(encoded("/\u{e9}\u{e9}\u{e9}", true, 4), "/%C3%A9");
    assert_eq!(encoded("/abcdef", false, 2), "/ab");
    assert_eq!(encoded("/%61bcdef", true, 1), "/a");
    // Within the bound, it is the whole encoding.
    assert_eq!(encoded("/\u{e9}", true, 7), "/%C3%A9");
    assert_eq!(encoded("/a$", false, 3), "/a$");
    assert_eq!(encoded("", true, 0), "");
}

#[test]
fn a_pattern_is_a_start_of_the_path_unless_a_dollar_ends_it() {
    assert!(matched("/a", "/a/b").0);
    assert!(matched("/a/b", "/a/b").0);
    assert!(!matched("/a/b", "/a").0);
    assert!(matched("/$", "/").0);
    assert!(!matched("/$", "/x").0);
    assert!(!matched("/a$", "/ab").0);
    // A `$` anywhere but at the end is itself.
    assert!(matched("/a$b", "/a$b").0);
    assert!(!matched("/a$b", "/ab").0);
    assert!(!matched("$", "/").0);
}

#[test]
fn a_star_matches_any_run_of_bytes() {
    // From real files that a reader of the rule up to its first `*` read
    // as a ban on the whole site.
    assert!(matched("/*.php$", "/index.php").0);
    assert!(!matched("/*.php$", "/index.php/x").0);
    assert!(!matched("/*.php$", "/").0);
    assert!(matched("/*account.php", "/shop/account.php").0);
    assert!(matched("/*action=", "/p?action=buy").0);
    assert!(!matched("/*action=", "/contact").0);
    assert!(matched("/a/*/c.php$", "/a/b/c.php").0);
    assert!(!matched("/a/*/c.php$", "/a/b/c.php5").0);
    assert!(matched("/a/*/c.php", "/a/b/c.php5").0);
    assert!(matched("/shop*", "/shop").0);
    assert!(matched("*", "/x").0);
    assert!(matched("/a*c*", "/abc").0);
    assert!(!matched("/a*c$", "/abd").0);
    assert!(matched("/a**b", "/ab").0);
    assert!(matched("*.gif$", "/x/y.gif").0);
    assert!(!matched("*.gif$", "/x/y.gift").0);
}

#[test]
fn a_rule_costs_at_most_its_length_times_the_path_s() {
    // Within the caps this is the worst a rule does to the matcher: every
    // `*` is tried from every byte, and the `b` it ends in is never found.
    let rule = format!("/{}b$", "a*".repeat(140));
    let path = format!("/{}", "a".repeat(1900));
    let (answer, steps) = matched(&rule, &path);
    assert!(!answer);
    let bound = (rule.len() + 1) * (path.len() + 1);
    assert!(steps <= bound, "{steps} steps, past {bound}");
    // And a rule that matches at once takes a step a byte.
    assert_eq!(matched("/a", "/abc"), (true, 3));
    assert_eq!(matched("/abc", "/abc"), (true, 4));
    assert_eq!(matched("/abc*", "/abc"), (true, 5));
}

#[test]
fn the_steps_are_counted_one_by_one_and_stop_the_match() {
    let pattern = encoded("/a*a*a*b$", false, usize::MAX);
    let path = encoded(&format!("/{}", "a".repeat(64)), true, usize::MAX);
    let mut left = usize::MAX;
    assert_eq!(matches(&pattern, path.as_bytes(), &mut left), Some(false));
    let needed = usize::MAX - left;
    let mut exact = needed;
    assert_eq!(matches(&pattern, path.as_bytes(), &mut exact), Some(false));
    assert_eq!(exact, 0);
    let mut short = needed - 1;
    assert_eq!(matches(&pattern, path.as_bytes(), &mut short), None);
    assert_eq!(short, 0);
    // The loop over the `*`s that end a pattern counts too.
    let mut left = 2;
    assert_eq!(matches("/**", b"/", &mut left), None);
    let mut left = 3;
    assert_eq!(matches("/**", b"/", &mut left), Some(true));
    assert_eq!(left, 0);
}
