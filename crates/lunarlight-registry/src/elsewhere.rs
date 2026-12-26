//! A next page outside the API its listing was asked of.

use lunarlight_http::base::origin_of;
use lunarlight_secret::withheld::Quoted;

use crate::answer::MOST_SAID;

/// A next page a listing named outside the API it was asked of, which was
/// not asked for: the credential goes nowhere else, and neither does any
/// request. The listing was read up to it, and what follows is unread.
///
/// A mirror that hands on the answers of the registry it mirrors names one,
/// as does a registry that is asked at another address than it writes its
/// own links with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Elsewhere {
    origin: Option<Quoted>,
}

impl Elsewhere {
    /// The next page at `url`.
    pub(crate) fn of(url: &str) -> Self {
        Self {
            origin: origin_of(url).map(|origin| Quoted::excerpt(&origin, MOST_SAID)),
        }
    }

    /// The origin it is at, its scheme, its host and any port, with anything
    /// that reads as a credential withheld; none where it is at none that
    /// every reader of the URL finds. The rest of the URL is not kept, as
    /// it may hold a credential.
    #[must_use]
    pub const fn origin(&self) -> Option<&Quoted> {
        self.origin.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_origin_alone_is_kept() {
        let elsewhere = Elsewhere::of("https://ana:hunter2@Other.Example:8443/v2/x?token=hunter2");
        assert_eq!(
            elsewhere.origin().map(Quoted::as_str),
            Some("https://other.example:8443")
        );
        assert!(!format!("{elsewhere:?}").contains("hunter2"));
        assert_eq!(Elsewhere::of("/v2/x").origin(), None);
    }

    #[test]
    fn no_more_of_it_is_kept_than_of_a_registry_s_words() {
        let long = format!("https://{}/", "a".repeat(MOST_SAID.saturating_mul(2)));
        let elsewhere = Elsewhere::of(&long);
        let kept = elsewhere
            .origin()
            .map(|origin| origin.as_str().chars().count());
        assert_eq!(kept, Some(MOST_SAID));
    }
}
