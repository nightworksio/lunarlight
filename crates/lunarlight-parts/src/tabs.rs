//! Tabs, of which one shows its panel.

use crate::attribute::{has, id, may, says};
use crate::{Attribute, Axis, Direction, Error, Key, Kind, Pressed, Step};

/// When the panel of a tab is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Activation {
    /// As the focus comes to its tab. For panels that are there at once.
    Automatic,
    /// As Enter or Space is pressed on its tab. For a panel that takes time
    /// to come, which would hold up a person who only passes by.
    Manual,
}

impl Activation {
    /// Both ways.
    pub const ALL: [Self; 2] = [Self::Automatic, Self::Manual];

    /// The way's name, in lower case.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Automatic => "automatic",
            Self::Manual => "manual",
        }
    }
}

lunarlight_named::named!(Activation);

/// What a key, or a press on a tab, came to.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Turn {
    /// The id of the tab the focus goes to.
    pub focus: String,
    /// The key of the tab whose panel shows.
    pub shown: String,
}

/// Tabs in a row or a column, each known by a key, and their panels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tabs {
    id: String,
    keys: Vec<String>,
    axis: Axis,
    direction: Direction,
    activation: Activation,
    shown: usize,
    active: usize,
}

impl Tabs {
    /// The tabs `keys`, whose list has the id `id`, in a row, with the panel
    /// of the first shown.
    ///
    /// # Errors
    ///
    /// [`Kind::Empty`] where there are none, and [`Kind::Twice`] where two
    /// have one key.
    pub fn new(id: &str, keys: Vec<String>, activation: Activation) -> Result<Self, Error> {
        if keys.is_empty() {
            return Err(Error::new(Kind::Empty, None));
        }
        let twice = keys
            .iter()
            .enumerate()
            .position(|(at, key)| keys.iter().take(at).any(|before| before == key));
        if twice.is_some() {
            return Err(Error::new(Kind::Twice, twice));
        }
        Ok(Self {
            id: id.to_owned(),
            keys,
            axis: Axis::Horizontal,
            direction: Direction::Ltr,
            activation,
            shown: 0,
            active: 0,
        })
    }

    /// Along `axis`, shown in `direction`. Tabs in a column leave the arrows
    /// left and right alone, and those in a row the arrows up and down, by
    /// which the page scrolls.
    #[must_use]
    pub const fn along(mut self, axis: Axis, direction: Direction) -> Self {
        self.axis = axis;
        self.direction = direction;
        self
    }

    /// The key of the tab whose panel shows.
    #[must_use]
    pub fn shown(&self) -> &str {
        self.key(self.shown)
    }

    fn key(&self, at: usize) -> &str {
        self.keys.get(at).map_or("", String::as_str)
    }

    fn turn(&self) -> Turn {
        Turn {
            focus: id(&self.id, self.key(self.active)),
            shown: self.shown().to_owned(),
        }
    }

    /// Goes to the tab `key` and shows its panel, as when a person presses
    /// on it. Nothing where there is no such tab.
    pub fn go(&mut self, key: &str) -> Option<Turn> {
        let at = self.keys.iter().position(|one| one == key)?;
        self.active = at;
        self.shown = at;
        Some(self.turn())
    }

    /// Answers what was `pressed`, where it is a key tabs know. The arrows go
    /// from the last tab to the first and back, Home and End to either end,
    /// and Enter and Space show the panel of the tab they are pressed on.
    /// None is theirs with Shift.
    pub fn press(&mut self, pressed: impl Into<Pressed>) -> Option<Turn> {
        let key = pressed.into().alone()?;
        if matches!(key, Key::Enter | Key::Space) {
            self.shown = self.active;
            return Some(self.turn());
        }
        let last = self.keys.len().saturating_sub(1);
        self.active = match Step::of(key, self.axis, self.direction)? {
            Step::Previous => self.active.checked_sub(1).unwrap_or(last),
            Step::Next if self.active < last => self.active.saturating_add(1),
            Step::Next | Step::First => 0,
            Step::Last => last,
            Step::PageBack | Step::PageOn => return None,
        };
        if self.activation == Activation::Automatic {
            self.shown = self.active;
        }
        Some(self.turn())
    }

    /// Tells that the focus left the tabs, so that Tab comes back to the one
    /// whose panel shows and not to one that was only passed by.
    pub const fn left(&mut self) {
        self.active = self.shown;
    }

    /// The attributes of the element that holds the tabs. It is called by a
    /// name of the caller's, where there is more than one on the page.
    #[must_use]
    pub fn attributes(&self) -> Vec<Attribute> {
        vec![
            has("id", &self.id),
            has("role", "tablist"),
            has("aria-orientation", self.axis.name()),
        ]
    }

    /// The attributes of the tab `key`, a `<button>`.
    #[must_use]
    pub fn tab(&self, key: &str) -> Option<Vec<Attribute>> {
        let at = self.keys.iter().position(|one| one == key)?;
        let own = id(&self.id, key);
        Some(vec![
            has("id", &own),
            has("role", "tab"),
            says("aria-selected", at == self.shown),
            has("aria-controls", &panel(&own)),
            has("tabindex", if at == self.active { "0" } else { "-1" }),
        ])
    }

    /// The attributes of the panel of the tab `key`. `reached` is whether
    /// the first thing in it can have the focus: where it cannot, Tab stops
    /// at the panel itself, so that a person without a mouse can scroll it
    /// and one who does not see it knows where they are.
    #[must_use]
    pub fn panel(&self, key: &str, reached: bool) -> Option<Vec<Attribute>> {
        let at = self.keys.iter().position(|one| one == key)?;
        let tab = id(&self.id, key);
        let hidden = (at != self.shown).then(String::new);
        let stop = (!reached).then(|| "0".to_owned());
        Some(vec![
            has("id", &panel(&tab)),
            has("role", "tabpanel"),
            has("aria-labelledby", &tab),
            may("tabindex", stop),
            may("hidden", hidden),
        ])
    }
}

/// The `id` of the panel of the tab whose own is `tab`. No key makes a `_`
/// that a letter past `f` follows, so it is never that of another tab.
fn panel(tab: &str) -> String {
    format!("{tab}_panel")
}
