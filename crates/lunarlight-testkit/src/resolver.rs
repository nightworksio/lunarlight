//! Names that stand for what a test says.

use std::collections::{BTreeMap, VecDeque};
use std::net::IpAddr;

use lunarlight_egress::{Resolver, Unresolved};

use crate::awaited::awaited;
use crate::held::Held;

/// A [`Resolver`] of the names a test gave it. Any other stands for nothing.
#[derive(Debug, Default)]
pub struct FakeResolver(Held<Names>);

type Looked = Result<Vec<IpAddr>, Unresolved>;

#[derive(Default)]
struct Names {
    answers: BTreeMap<String, VecDeque<Looked>>,
    asked: Vec<String>,
}

impl FakeResolver {
    /// The resolver, where `host` stands for `addresses`.
    ///
    /// A host that is given more than once stands for each in turn, and for the
    /// last from then on: what a name does that passes a check and then leads
    /// somewhere else.
    #[must_use]
    pub fn with<A: Into<IpAddr>>(self, host: &str, addresses: impl IntoIterator<Item = A>) -> Self {
        self.answering(host, Ok(addresses.into_iter().map(Into::into).collect()))
    }

    /// The resolver, where `host` cannot be looked up, for the reason `why`. It
    /// takes its turn as an answer does.
    #[must_use]
    pub fn failing(self, host: &str, why: &str) -> Self {
        self.answering(host, Err(Unresolved(why.to_owned())))
    }

    fn answering(self, host: &str, answer: Looked) -> Self {
        let host = host.to_ascii_lowercase();
        self.0
            .lock()
            .answers
            .entry(host)
            .or_default()
            .push_back(answer);
        self
    }

    /// Every name it was asked for, in order.
    #[must_use]
    pub fn asked(&self) -> Vec<String> {
        self.0.lock().asked.clone()
    }

    fn answer(&self, host: &str) -> Looked {
        let mut names = self.0.lock();
        names.asked.push(host.to_owned());
        // A name carries no case.
        let answers = names.answers.get_mut(&host.to_ascii_lowercase());
        let answer = answers.and_then(|answers| {
            let answer = answers.pop_front()?;
            if answers.is_empty() {
                answers.push_back(answer.clone());
            }
            Some(answer)
        });
        answer.unwrap_or_else(|| Ok(Vec::new()))
    }
}

impl Resolver for FakeResolver {
    async fn addresses(&self, host: &str) -> Looked {
        awaited(|| self.answer(host)).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::finished;

    #[test]
    fn a_name_stands_for_what_it_was_given_and_any_other_for_nothing() {
        let resolver =
            FakeResolver::default().with("api.example", [[192, 0, 2, 1], [192, 0, 2, 2]]);
        let both = vec![[192, 0, 2, 1].into(), [192, 0, 2, 2].into()];
        assert_eq!(finished(resolver.addresses("API.example")), Ok(both));
        assert_eq!(finished(resolver.addresses("other.example")), Ok(vec![]));
        assert_eq!(resolver.asked(), ["API.example", "other.example"]);
    }

    #[test]
    fn a_name_that_moves_stays_where_it_moved_to() {
        let resolver = FakeResolver::default()
            .with("Api.example", [[192, 0, 2, 1]])
            .failing("api.example", "no server answered")
            .with("api.example", [[127, 0, 0, 1]]);
        let look = || finished(resolver.addresses("api.example"));
        assert_eq!(look(), Ok(vec![[192, 0, 2, 1].into()]));
        assert_eq!(look(), Err(Unresolved("no server answered".to_owned())));
        assert_eq!(look(), Ok(vec![[127, 0, 0, 1].into()]));
        assert_eq!(look(), Ok(vec![[127, 0, 0, 1].into()]));
    }
}
