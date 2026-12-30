use super::*;

#[test]
fn each_direction_has_its_name() {
    assert_eq!(Direction::Ltr.name(), "ltr");
    assert_eq!(Direction::Rtl.name(), "rtl");
    assert_eq!(Direction::ALL.map(Direction::name), ["ltr", "rtl"]);
}

#[test]
fn a_direction_is_found_by_its_name_alone() {
    for direction in Direction::ALL {
        assert_eq!(Direction::named(direction.name()), Some(direction));
    }
    for other in ["", "auto", "RTL", "right-to-left", "ltr "] {
        assert_eq!(Direction::named(other), None, "{other}");
    }
}
