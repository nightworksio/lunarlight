//! Where the focus goes after an action.

/// Where the browser's focus goes after something was done: the places the
/// caller names, in its order of preference, and the one that is always
/// there.
///
/// An element that has the focus and is taken out of the page drops it to
/// the top, and a person who does not see the page is lost there (WCAG 2.2,
/// 2.4.3, Focus Order). So each action says where the focus goes, and what
/// holds when that place is gone by then is said with it: the next one that
/// is there.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Plan {
    wanted: Vec<String>,
    last: String,
}

impl Plan {
    /// The focus goes to the element `last`, by its id: one that is there
    /// whatever was done, such as the heading of the page's main part, with
    /// a `tabindex` of `-1`.
    #[must_use]
    pub fn new(last: &str) -> Self {
        Self {
            wanted: Vec::new(),
            last: last.to_owned(),
        }
    }

    /// Before that, and after what was named before it, to the element `id`.
    #[must_use]
    pub fn or(mut self, id: &str) -> Self {
        self.wanted.push(id.to_owned());
        self
    }

    /// The element the focus goes to: the first that `there` says is in the
    /// page and can take it. Nothing where not even the last is, which is a
    /// fault of the page: the caller is to say so, since the browser will
    /// have put the focus at the top.
    #[must_use]
    pub fn settle(&self, there: &dyn Fn(&str) -> bool) -> Option<&str> {
        let mut places = self.wanted.iter().chain(std::iter::once(&self.last));
        places.find(|id| there(id)).map(String::as_str)
    }
}
