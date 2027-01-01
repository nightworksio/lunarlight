//! A refusal that is given again, told in the language of whoever reads it.

use lunarlight_said::Said;

use super::*;
use crate::{Reader, Readers};

/// A reader who is told everything in Dutch.
struct Dutch;

impl Readers for Dutch {
    fn reader(&self, _: &mut Parts) -> Arc<dyn Reader> {
        Arc::new(Self)
    }
}

impl Reader for Dutch {
    fn languages(&self) -> Vec<String> {
        vec!["nl".to_owned()]
    }

    fn told(&self, said: &Said<'_>, language: &str) -> Option<String> {
        Some(format!("<{language}: {}>", said.id()))
    }

    fn varies(&self) -> Option<&str> {
        None
    }
}

#[test]
fn a_refusal_given_again_is_told_as_the_first_was() {
    let bench = Bench::default();
    let again = bench
        .idempotent()
        .giving_again(|status| status == StatusCode::NOT_FOUND);
    let app = bench.app(again, |_| Refusal::NotFound).readers(Dutch);
    let [first, second] = [(); 2].map(|()| answered(&app, payment()));
    assert_eq!(bench.times(), 1);
    let said = String::from_utf8_lossy(first.body()).into_owned();
    assert!(said.contains("<nl: moth.refused.not_found>"), "{said}");
    assert_eq!(second.body(), first.body());
}
