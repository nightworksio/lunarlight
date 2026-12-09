use super::*;

const FILE: &str = "watch.{$DOMAIN} {\n\treverse_proxy media:8096\n}\n";

fn regions() -> Regions {
    Regions::new("# >>> app: ", "# <<< app: ")
        .unwrap()
        .noting(
            " (written by app; an edit inside this region is kept, and stops app taking it out)",
        )
        .unwrap()
}

fn put(text: &str, owner: &str, body: &str) -> String {
    regions().put(text, owner, body).unwrap()
}

#[test]
fn a_region_put_in_is_found_holding_exactly_what_was_put() {
    let written = put(FILE, "plugin comics", "comics.x {\n}\n");
    assert_eq!(
        regions().within(&written, "plugin comics"),
        Some("comics.x {\n}\n")
    );
    assert!(written.starts_with(FILE), "{written}");
    assert_eq!(
        written,
        format!(
            "{FILE}\n# >>> app: plugin comics (written by app; an edit inside this region is kept, \
             and stops app taking it out)\ncomics.x {{\n}}\n# <<< app: plugin comics\n"
        )
    );
}

#[test]
fn taking_a_region_out_gives_back_the_file_it_was_put_into() {
    let written = put(FILE, "plugin comics", "comics.x {\n}\n");
    assert_eq!(
        regions().without(&written, "plugin comics").as_deref(),
        Some(FILE)
    );
}

#[test]
fn a_body_with_no_last_line_end_and_a_file_with_none_still_make_whole_lines() {
    let written = put("no line end", "plugin comics", "one line");
    assert_eq!(
        regions().within(&written, "plugin comics"),
        Some("one line\n")
    );
    assert_eq!(
        regions().without(&written, "plugin comics").as_deref(),
        Some("no line end\n")
    );
}

#[test]
fn a_region_takes_the_file_s_line_end() {
    let written = put("a\r\nb\r\n", "x", "c");
    assert!(written.ends_with("\r\n\r\n# >>> app: x (written by app; an edit inside this region is kept, and stops app taking it out)\r\nc\r\n# <<< app: x\r\n"));
    assert_eq!(regions().within(&written, "x"), Some("c\r\n"));
    assert_eq!(
        regions().without(&written, "x").as_deref(),
        Some("a\r\nb\r\n")
    );
}

#[test]
fn an_empty_file_and_an_empty_body_are_still_a_region() {
    let written = put("", "plugin comics", "");
    assert_eq!(regions().within(&written, "plugin comics"), Some(""));
    assert_eq!(
        regions().without(&written, "plugin comics").as_deref(),
        Some("")
    );
}

#[test]
fn putting_again_replaces_the_region_rather_than_adding_a_second() {
    let once = put(FILE, "plugin comics", "first\n");
    let twice = put(&once, "plugin comics", "second\n");
    assert_eq!(
        twice.matches(&regions().opening("plugin comics")).count(),
        1
    );
    assert_eq!(regions().within(&twice, "plugin comics"), Some("second\n"));
}

#[test]
fn putting_again_replaces_every_region_of_the_owner() {
    let twice = format!("{}{}", put("", "x", "one\n"), put("", "x", "two\n"));
    let put = put(&twice, "x", "three\n");
    assert_eq!(regions().owners(&put), ["x"]);
    assert_eq!(regions().within(&put, "x"), Some("three\n"));
}

#[test]
fn two_owners_keep_two_regions_and_taking_one_leaves_the_other() {
    let both = put(&put(FILE, "plugin a", "a\n"), "plugin b", "b\n");
    assert_eq!(regions().owners(&both), ["plugin a", "plugin b"]);
    let left = regions().without(&both, "plugin a").unwrap_or_default();
    assert_eq!(regions().within(&left, "plugin a"), None);
    assert_eq!(regions().within(&left, "plugin b"), Some("b\n"));
    assert_eq!(regions().without(&left, "plugin b").as_deref(), Some(FILE));
}

/// A region whose closing mark is gone is not a region, so nothing is
/// found to take out and the lines stay exactly where they are.
#[test]
fn a_region_with_an_edited_mark_is_not_found() {
    let written = put(FILE, "plugin comics", "comics\n");
    let edited = written.replace(&regions().closing("plugin comics"), "# the end");
    assert_eq!(regions().within(&edited, "plugin comics"), None);
    assert_eq!(regions().without(&edited, "plugin comics"), None);
    assert!(regions().holds(&edited), "the opening line is there");
    assert!(!regions().holds(FILE));
}

#[test]
fn a_closing_mark_naming_somebody_else_does_not_close_the_region() {
    let written = put(FILE, "plugin comics", "comics\n");
    let edited = written.replace(
        &regions().closing("plugin comics"),
        &regions().closing("plugin other"),
    );
    assert_eq!(regions().within(&edited, "plugin comics"), None);
}

#[test]
fn a_second_opening_before_the_close_leaves_the_first_out() {
    let opening = regions().opening("x");
    let text = format!("{opening}\na\n{opening}\nb\n# <<< app: x\n");
    assert_eq!(regions().within(&text, "x"), Some("b\n"));
}

#[test]
fn a_closing_mark_with_nothing_opened_is_left_alone() {
    let text = format!("{FILE}{}\n", regions().closing("plugin comics"));
    assert_eq!(regions().within(&text, "plugin comics"), None);
    assert_eq!(regions().without(FILE, "plugin comics"), None);
}

/// What a pass over the shipped file intends, carrying what is on disk, is
/// what is on disk, byte for byte, which is what keeps that pass from
/// writing the shipped copy over a region.
#[test]
fn the_shipped_file_carrying_the_regions_on_disk_is_the_file_on_disk() {
    let on_disk = put(&put(FILE, "plugin a", "a\n"), "plugin b", "b\n");
    assert_eq!(regions().carried(&on_disk, FILE).unwrap(), on_disk);
    assert_eq!(regions().carried(FILE, FILE).unwrap(), FILE);
}

#[test]
fn marks_that_could_be_read_as_each_other_or_as_nothing_are_refused() {
    for (opens, closes) in [
        ("", "b"),
        ("a", " "),
        ("a\n", "b"),
        ("a", "b\r"),
        ("# x", "# x end"),
        ("# xy", "# x"),
    ] {
        assert_eq!(
            Regions::new(opens, closes).map_err(|error| error.kind()),
            Err("marks"),
            "{opens:?} {closes:?}"
        );
    }
    let marks = Regions::new("# >", "# <").unwrap();
    assert_eq!(
        marks.clone().noting("a\nb").map_err(|error| error.kind()),
        Err("marks")
    );
    assert_eq!(
        format!("{marks:?}"),
        "Regions { opens: \"# >\", closes: \"# <\", note: \"\", .. }"
    );
}

#[test]
fn an_owner_or_a_body_that_would_break_the_region_is_refused() {
    let refused = |owner: &str, body: &str| {
        regions()
            .put(FILE, owner, body)
            .map_err(|error| error.kind())
    };
    assert_eq!(refused("a\nb", ""), Err("line_break"));
    assert_eq!(refused("", ""), Err("key"));
    assert_eq!(refused("x", "ok\n# <<< app: x\n"), Err("body"));
    assert_eq!(refused("x", "# >>> app: y"), Err("body"));
    assert!(refused("x", " # <<< app: x is indented, so no mark").is_ok());
}

/// Marks short enough to write arrangements of them out.
fn short() -> Regions {
    Regions::new("> ", "< ").unwrap()
}

/// `text` with the owner's regions taken out the long way: the first one
/// found, and again, until none is found.
fn cleared_again(text: &str, owner: &str) -> String {
    let mut written = text.to_owned();
    while let Some(without) = short().without(&written, owner) {
        written = without;
    }
    written
}

#[test]
fn taking_out_every_region_in_one_pass_answers_as_taking_them_out_one_by_one() {
    let pieces = ["> a", "> b", "< a", "< b", "", "x", "\r"];
    let mut arrangements = vec![String::new()];
    for _ in 0..5 {
        let longer: Vec<String> = arrangements
            .iter()
            .flat_map(|text| pieces.iter().map(move |piece| format!("{text}{piece}\n")))
            .collect();
        arrangements.extend(longer);
        arrangements.dedup();
    }
    for text in &arrangements {
        for ended in [text.clone(), text.trim_end_matches('\n').to_owned()] {
            assert_eq!(
                short().cleared(&ended, |owner| owner == "a"),
                cleared_again(&ended, "a"),
                "{ended:?}"
            );
        }
    }
}

#[test]
fn a_region_inside_another_of_its_owner_is_taken_out_with_it() {
    let text = "> a\n> a\none\n< a\n< a\n";
    assert_eq!(short().owners(text), ["a"]);
    assert_eq!(short().put(text, "a", "two\n").unwrap(), "> a\ntwo\n< a\n");
    let other = "> b\n> a\none\n< a\n< b\n";
    let written = short().put(other, "a", "two\n").unwrap();
    assert_eq!(written, "> b\n< b\n\n> a\ntwo\n< a\n");
    assert_eq!(short().owners(&written), ["b", "a"]);
}

#[test]
fn any_closing_line_ends_what_was_opened() {
    let text = "> a\none\n< b\n< a\n";
    assert_eq!(short().owners(text), Vec::<&str>::new());
    assert_eq!(short().within(text, "a"), None);
    assert_eq!(
        short().put(text, "a", "").unwrap(),
        format!("{text}\n> a\n< a\n")
    );
}

#[test]
fn a_lone_carriage_return_is_part_of_the_line() {
    assert_eq!(short().owners("> a\n< a\r"), Vec::<&str>::new());
    assert_eq!(short().owners("> a\r\n< a\r\n"), ["a"]);
}

#[test]
fn a_file_past_the_limits_or_one_a_region_would_make_so_is_refused() {
    let bounded = short().limits(Limits::new().lines(4));
    let refused = bounded.put("1\n2\n3\n4\n5\n", "a", "").unwrap_err();
    assert_eq!((refused.kind(), refused.at()), ("too_many_lines", Some(8)));
    let grown = bounded.put("1\n", "a", "b\n").unwrap_err();
    assert_eq!((grown.kind(), grown.line()), ("too_many_lines", Some(5)));
    assert_eq!(bounded.put("1\n", "a", "").unwrap(), "1\n\n> a\n< a\n");
    let on_disk = bounded.carried("1\n2\n3\n4\n5\n", "").unwrap_err();
    assert_eq!(on_disk.kind(), "too_many_lines");
    let large = short().limits(Limits::new().bytes(3));
    assert_eq!(
        large.put("", "a", "").map_err(|error| error.kind()),
        Err("too_large")
    );
    assert_eq!(bounded.carried("> a\n< a\n", "").unwrap(), "> a\n< a\n");
}
