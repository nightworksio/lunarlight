use lunarlight_messageformat::Syntax;

use super::*;

/// How long `text` is at its longest, each argument as long as `most`
/// says, isolated where `isolated`.
fn measured(text: &str, most: &[(&str, u64)], isolated: bool) -> Option<u64> {
    let message = Message::parse(text, Syntax::Two).unwrap();
    let of = |name: &str| {
        most.iter()
            .find(|(named, _)| *named == name)
            .map(|(_, most)| *most)
    };
    longest(
        &message,
        &Measure {
            most: &of,
            isolated,
        },
    )
}

#[test]
fn words_are_counted_in_characters_and_not_in_bytes() {
    assert_eq!(measured("Snooze", &[], false), Some(6));
    assert_eq!(measured("café ☕", &[], false), Some(6));
    // A character beyond the first plane is one, not two halves.
    assert_eq!(measured("😀", &[], false), Some(1));
    assert_eq!(measured("", &[], false), Some(0));
}

#[test]
fn an_argument_is_as_long_as_its_most_says() {
    assert_eq!(
        measured("Snooze {$lasts}", &[("lasts", 20)], false),
        Some(27)
    );
    assert_eq!(
        measured("{$a} and {$b :integer}", &[("a", 3), ("b", 4)], false),
        Some(12)
    );
    assert_eq!(measured("Snooze {$lasts}", &[], false), None);
}

#[test]
fn a_literal_is_as_long_as_it_is_written() {
    assert_eq!(measured("a{|bcd|}e", &[], false), Some(5));
}

#[test]
fn an_expression_of_no_value_has_no_known_length() {
    assert_eq!(measured("a{:string}", &[], false), None);
}

#[test]
fn a_choice_is_as_long_as_its_longest_variant() {
    let text = ".input {$n :integer}\n.match $n\none {{an hour}}\n* {{{$n} hours, or longer}}";
    assert_eq!(measured(text, &[("n", 3)], false), Some(20));
    let short = ".input {$n :integer}\n.match $n\none {{a very long hour indeed}}\n* {{{$n} h}}";
    assert_eq!(measured(short, &[("n", 3)], false), Some(23));
}

#[test]
fn a_declaration_is_as_long_as_what_it_writes() {
    let text = ".local $x = {$n :integer}\n.local $y = {|four|}\n{{{$x}-{$y}}}";
    assert_eq!(measured(text, &[("n", 2)], false), Some(7));
    // An input is its argument's.
    let input = ".input {$n :integer}\n{{{$n}}}";
    assert_eq!(measured(input, &[("n", 2)], false), Some(2));
    assert_eq!(measured(input, &[], false), None);
    let unknown = ".local $x = {:string}\n{{{$x}}}";
    assert_eq!(measured(unknown, &[], false), None);
}

#[test]
fn a_variant_of_no_known_length_leaves_the_whole_unknown() {
    let text = ".input {$n :integer}\n.match $n\none {{one}}\n* {{{$m}}}";
    assert_eq!(measured(text, &[("n", 3)], false), None);
}

#[test]
fn markup_is_no_character() {
    assert_eq!(measured("{#b}bold{/b}", &[], false), Some(4));
}

#[test]
fn each_value_isolated_is_two_marks_longer() {
    assert_eq!(
        measured("Snooze {$lasts}", &[("lasts", 20)], true),
        Some(29)
    );
    assert_eq!(measured("{|a|}{$b}", &[("b", 1)], true), Some(6));
    // Text and markup are not isolated.
    assert_eq!(measured("ab{#b}{/b}", &[], true), Some(2));
}

#[test]
fn a_length_past_what_is_counted_stays_at_the_most() {
    assert_eq!(
        measured("{$a}{$b}", &[("a", u64::MAX), ("b", 1)], false),
        Some(u64::MAX)
    );
    assert_eq!(measured("{$a}", &[("a", u64::MAX)], true), Some(u64::MAX));
}

#[test]
fn what_stands_for_a_withheld_value_is_counted_in_characters() {
    assert_eq!(withheld(), 10);
}
