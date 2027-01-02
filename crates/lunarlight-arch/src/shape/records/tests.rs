use super::*;
use crate::shape::tests::read;

#[test]
fn a_record_may_gain_a_field() {
    let text = "pub struct Open { pub at: usize }\n\
        #[non_exhaustive]\npub struct Kept { pub at: usize }\n\
        pub struct Private { at: usize }\n\
        pub struct Inner { pub(crate) at: usize }\n\
        struct Hidden { pub at: usize }\n\
        pub struct Pair { pub at: usize }\n\
        pub struct Empty;\n\
        pub struct Json<T>(pub T);\n\
        pub struct Held<F>(pub F) where F: Fn() -> u8;\n\
        pub enum Kind { At }\n";
    let found: Vec<String> = findings(&read("src/lib.rs", text), &["Pair"])
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        found,
        [
            "src/lib.rs:1: `Open` has a named public field and is not `#[non_exhaustive]`, so a field added to it breaks its readers; mark it, or keep its fields private"
        ]
    );
}

#[test]
fn what_is_written_out_is_listed_once_and_in_order() {
    assert!(WRITTEN.is_sorted());
    assert!(WRITTEN.windows(2).all(|pair| pair.first() != pair.last()));
}
