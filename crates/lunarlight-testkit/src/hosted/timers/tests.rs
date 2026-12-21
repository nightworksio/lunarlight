use super::*;

#[test]
fn a_count_is_read_as_the_two_numbers_timers_mjs_writes() {
    assert_eq!(
        Timers::read("12 3"),
        Some(Timers {
            set: 12,
            waiting: 3
        })
    );
    for unread in ["", "12", "12 ", " 3", "12 3 4", "a 3", "12 b", "-1 0"] {
        assert_eq!(Timers::read(unread), None, "{unread:?}");
    }
}

#[test]
fn a_count_is_read_as_it_is_handed_over_or_is_none() {
    assert_eq!(
        Timers::counted(|| Some("2 1".to_owned())),
        Some(Timers { set: 2, waiting: 1 })
    );
    assert_eq!(Timers::counted(|| Some("2".to_owned())), None);
    assert_eq!(Timers::counted(|| None), None);
}

#[test]
fn what_sets_a_timer_and_leaves_none_waiting_is_as_it_should_be() {
    for (before, after) in [("0 0", "1 0"), ("4 2", "9 2"), ("4 2", "5 1")] {
        let left = Timers::left("a dial", Timers::read(before), Timers::read(after));
        assert_eq!(left, None, "{before} then {after}");
    }
}

#[test]
fn what_leaves_a_timer_waiting_is_told_with_both_counts() {
    let left = Timers::left("a dial", Timers::read("1 0"), Timers::read("2 1"));
    assert_eq!(
        left.as_deref(),
        Some("a dial left timers waiting: 1 set, 0 waiting before and 2 set, 1 waiting after")
    );
}

#[test]
fn what_sets_no_timer_is_told_so_as_its_count_holds_nothing_of_it() {
    for after in ["3 0", "2 0"] {
        let left = Timers::left("a request", Timers::read("3 0"), Timers::read(after));
        assert_eq!(
            left,
            Some(format!(
                "a request set no timer, so the count shows nothing of it: 3 set, 0 waiting before and {} after",
                Timers::read(after).unwrap()
            ))
        );
    }
}

#[test]
fn a_count_that_was_not_read_is_told_so() {
    let one = Timers::read("1 0");
    for (before, after, said) in [
        (None, one, "none before and 1 set, 0 waiting after"),
        (one, None, "1 set, 0 waiting before and none after"),
        (None, None, "none before and none after"),
    ] {
        let left = Timers::left("a request", before, after);
        assert_eq!(
            left,
            Some(format!(
                "a request: the Worker's timers were not counted, {said}"
            ))
        );
    }
}
