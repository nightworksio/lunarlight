use super::*;
use crate::shape::tests::read;

fn found(text: &str) -> Vec<String> {
    findings(&read("src/lib.rs", text), &["Property"])
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn a_setter_is_named_after_what_it_sets() {
    let text = "impl Rules {\n\
        pub fn with_issuer(mut self, issuer: &str) -> Self { self }\n\
        pub fn with_audience(self, audience: &str) -> Result<Rules, Error> { Ok(self) }\n\
        pub fn leeway(self, leeway: Duration) -> Self { self }\n\
        fn with_hidden(self) -> Self { self }\n\
        pub fn with_capacity(most: usize) -> Self { Self }\n\
        pub fn with_all(&self, all: &str) -> bool { true }\n}\n\
        impl Property { pub fn with_param(self, name: &str) -> Self { self } }\n\
        impl Sets for Rules { fn with_shown(self) -> Self { self } }\n";
    assert_eq!(
        found(text),
        [
            "src/lib.rs:2: `Rules::with_issuer` sets what `Rules` does not answer by that name; name it `issuer`, as a setter of a `Limits` is named",
            "src/lib.rs:3: `Rules::with_audience` sets what `Rules` does not answer by that name; name it `audience`, as a setter of a `Limits` is named",
        ]
    );
}

#[test]
fn a_type_that_answers_what_it_sets_keeps_with_for_every_setter() {
    let text = "impl Event {\n    pub fn with_summary(self, summary: &str) -> Self { self }\n\
        pub fn with_rule(self, rule: Rule) -> Self { self }\n}\n\
        impl Event {\n    pub fn summary(&self) -> &str { \"\" }\n}\n";
    assert_eq!(found(text), Vec::<String>::new());
}

#[test]
fn a_type_that_answers_what_it_sets_by_a_trait_keeps_with() {
    let text = "impl FakeSamples {\n    pub fn with_metadata(self, metadata: Metadata) -> Self { self }\n}\n\
        impl Samples for FakeSamples {\n    async fn metadata(&self, name: &str) -> u8 { 1 }\n}\n";
    assert_eq!(found(text), Vec::<String>::new());
}
