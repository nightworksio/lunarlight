use super::*;

/// The consumers of a feature crate's queues, by name.
#[derive(Debug, PartialEq, Eq)]
struct Consumers(Vec<&'static str>);

impl Feature for Consumers {
    fn work(&self) -> Option<&'static str> {
        Some("the consumers of its queues")
    }
}

/// A part nothing is left to do of.
#[derive(Debug, PartialEq, Eq)]
struct Contract(u8);

impl Feature for Contract {
    fn work(&self) -> Option<&'static str> {
        None
    }
}

#[test]
fn an_application_keeps_one_part_of_each_type() {
    let app = App::new(()).keep(Consumers(vec!["mail"])).keep(Contract(1));
    assert_eq!(app.feature(), Some(&Consumers(vec!["mail"])));
    assert_eq!(app.feature(), Some(&Contract(1)));
    let mut app = app.keep(Consumers(vec!["pages"]));
    assert_eq!(app.take_feature(), Some(Consumers(vec!["pages"])));
    assert_eq!(app.take_feature::<Consumers>(), None);
    assert_eq!(app.feature::<Consumers>(), None);
    assert_eq!(app.feature(), Some(&Contract(1)));
}

#[test]
fn what_an_application_keeps_is_kept_through_its_start() {
    let app = App::new(()).keep(Contract(2));
    let started = lunarlight_testkit::answered(app.start()).unwrap().unwrap();
    assert_eq!(started.feature(), Some(&Contract(2)));
}
