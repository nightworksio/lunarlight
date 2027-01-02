//! Leaving a page that holds a text that is not saved.

use std::collections::BTreeSet;

/// How a person leaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Way {
    /// By a link or a button within the application, which has not gone yet.
    Link,
    /// By the browser's back or forward, which tells the page (`popstate`)
    /// once it has gone.
    Back,
    /// By closing the tab, loading the page again or going to another site
    /// (`beforeunload`).
    Close,
}

impl Way {
    /// Every way.
    pub const ALL: [Self; 3] = [Self::Link, Self::Back, Self::Close];

    /// The way's name, in lower case.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Link => "link",
            Self::Back => "back",
            Self::Close => "close",
        }
    }
}

lunarlight_named::named!(Way);

/// What becomes of leaving.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Leave {
    /// Nothing would be lost: go.
    Go,
    /// The person is kept here.
    Stay {
        /// Whether the browser went already, and is to be sent back to this
        /// page before anything else.
        back: bool,
        /// Whether the application is to ask, in its own dialog and words.
        /// It is not where it is asking already.
        ask: bool,
    },
    /// The browser is to ask, by its own dialog and in its own words.
    Browser,
}

impl Leave {
    /// The answer's name, in lower case.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Go => "go",
            Self::Stay { .. } => "stay",
            Self::Browser => "browser",
        }
    }
}

/// One guard over every way out of a page, by what on it is not saved.
///
/// What a browser lets a page do differs by the way:
///
/// - A link of the application's own has not gone yet, so the application
///   asks in its own words, and goes or stays.
/// - Back and forward have gone by the time the page is told, so the page
///   goes to where it was first, and asks then.
/// - As a tab closes a page may only have the browser ask, which shows words
///   of its own, and only where the person did something on the page. On a
///   phone it is often not told at all. So a text that must not be lost is
///   kept as a draft when the page is hidden (`visibilitychange`), and this
///   is a courtesy over that.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Leaving {
    unsaved: BTreeSet<String>,
    asked: Option<Way>,
}

impl Leaving {
    /// A page on which everything is saved.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            unsaved: BTreeSet::new(),
            asked: None,
        }
    }

    /// What `part` holds is not saved.
    pub fn changed(&mut self, part: &str) {
        self.unsaved.insert(part.to_owned());
    }

    /// What `part` holds is saved, or is as it was.
    pub fn saved(&mut self, part: &str) {
        self.unsaved.remove(part);
    }

    /// Whether anything is not saved. A page listens to the closing of its
    /// tab only while this is so, since a browser keeps a page that listens
    /// out of the cache that makes going back to it instant.
    #[must_use]
    pub fn is_unsaved(&self) -> bool {
        !self.unsaved.is_empty()
    }

    /// The person is leaving by `way`.
    ///
    /// A question that was asked stays so until it is [answered](Self::answered),
    /// though all is saved meanwhile: the dialog is still open, and whoever
    /// answers it goes the way they were going. To leave without being asked
    /// ends it, as the page the dialog was on is gone.
    pub fn leave(&mut self, way: Way) -> Leave {
        if self.unsaved.is_empty() {
            self.asked = None;
            return Leave::Go;
        }
        let ask = self.asked.is_none();
        let back = match way {
            Way::Link => false,
            Way::Back => true,
            Way::Close => return Leave::Browser,
        };
        if ask {
            self.asked = Some(way);
        }
        Leave::Stay { back, ask }
    }

    /// The person answered the application's own dialog: `leave` is whether
    /// they give up what is not saved. Answers the way to go now, the one
    /// they were asked about, where they do.
    pub fn answered(&mut self, leave: bool) -> Option<Way> {
        let way = self.asked.take().filter(|_| leave)?;
        self.unsaved.clear();
        Some(way)
    }
}
