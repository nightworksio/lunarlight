use std::sync::Mutex;

use lunarlight_testkit::FakeScrub;

use super::*;
use crate::{Scribe, Told};

#[test]
fn each_level_is_found_by_its_name_from_the_least_to_the_most() {
    assert_eq!(
        Level::ALL.map(Level::name),
        ["debug", "info", "warning", "error"]
    );
    assert!(Level::ALL.is_sorted());
    for level in Level::ALL {
        assert_eq!(Level::named(level.name()), Some(level));
        assert_eq!(level.to_string(), level.name());
    }
    // A name is the one spelling, and a misspelt one names what it meant.
    assert_eq!(Level::named("Warning"), None);
    assert_eq!(Level::named("warn"), None);
    assert_eq!(Level::nearest("warnin"), Some(Level::Warning));
}

#[test]
fn a_sink_from_a_level_up_hands_on_that_level_and_those_above_it() {
    let scribe = Scribe::new(FakeScrub::shipped(), "shop");
    for (place, from) in Level::ALL.into_iter().enumerate() {
        let written = Mutex::new(Vec::new());
        let sink = AtLeast::new(from, |line: &Line| {
            written.lock().unwrap().push(line.level());
        });
        for level in Level::ALL {
            sink.write(&scribe.line(&Told::new(level, "said")));
        }
        assert_eq!(*written.lock().unwrap(), Level::ALL[place..], "{from}");
    }
}
