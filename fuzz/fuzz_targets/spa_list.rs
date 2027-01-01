//! `lunarlight_spa` reads any text as the list of a build's files without
//! stopping the process, and a list it read is the one it writes.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_spa::List;

fuzz_target!(|text: &str| {
    if let Ok(list) = List::read(text) {
        assert!(list.names().next().is_some(), "a list has a page");
        assert_eq!(List::read(&list.write()), Ok(list));
    }
});
