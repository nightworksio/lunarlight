//! A list walked by keys, of a few rows or of many thousands.

use std::collections::HashSet;
use std::collections::hash_map::RandomState;

use crate::attribute::{has, id, may, says};
use crate::heights::{Heights, LEVELS};
use crate::{Attribute, Axis, Direction, Edge, Error, Kind, Pressed, Step};

mod choice;
mod mark;
mod places;
mod walks;

pub use mark::Mark;

use places::Places;
use walks::Walks;

/// The most rows of a list: 1,048,576. A browser's page is not much taller
/// than so many rows of one line.
pub const MOST_ROWS: usize = 1 << LEVELS;

/// The most rows that are drawn at once, however low each is said to be.
pub const MOST_DRAWN: usize = 500;

/// The greatest height of a row, in the caller's unit: a greater one is
/// taken as this, so that no sum of heights passes what a number of
/// JavaScript holds exactly.
pub const MOST_HEIGHT: u32 = 1 << 24;

/// What a list is to a person who does not see it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    /// Something is chosen from it: `listbox`, of `option`s.
    Listbox,
    /// Each does something: `menu`, of `menuitem`s.
    Menu,
    /// It is read and gone through: `list`, of `listitem`s.
    List,
    /// Each holds a link or a button, which is what is walked: `list`, of
    /// `listitem`s. The row has the role and what is in it keeps its own, so
    /// that a screen reader says that it is a link. [`List::link`] answers
    /// the attributes of that element.
    Links,
}

impl Role {
    /// Every role.
    pub const ALL: [Self; 4] = [Self::Listbox, Self::Menu, Self::List, Self::Links];

    /// The role's name, in lower case.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Listbox => "listbox",
            Self::Menu => "menu",
            Self::List => "list",
            Self::Links => "links",
        }
    }

    /// The role of the list, as ARIA names it.
    #[must_use]
    pub const fn list(self) -> &'static str {
        match self {
            Self::Listbox => "listbox",
            Self::Menu => "menu",
            Self::List | Self::Links => "list",
        }
    }

    /// The role of each of its rows.
    #[must_use]
    pub const fn row(self) -> &'static str {
        match self {
            Self::Listbox => "option",
            Self::Menu => "menuitem",
            Self::List | Self::Links => "listitem",
        }
    }
}

lunarlight_named::named!(Role);

/// Where the browser's focus is while a list is walked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Focus {
    /// On the row itself, which alone can be reached by Tab: a roving
    /// `tabindex`. It is the way for a list of its own, since the browser
    /// scrolls to the row and every screen reader follows the focus.
    Roving,
    /// On another element, which names the row by `aria-activedescendant`:
    /// for a list beside a text field that is typed in all the while, as
    /// one that filters it.
    Pointed,
}

impl Focus {
    /// Both ways.
    pub const ALL: [Self; 2] = [Self::Roving, Self::Pointed];

    /// The way's name, in lower case.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Roving => "roving",
            Self::Pointed => "pointed",
        }
    }
}

lunarlight_named::named!(Focus);

/// What is seen of a list: how far it is scrolled, how much of it shows and
/// how far beyond that its rows are drawn, in the unit of its heights. Each
/// is along the list's own line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct View {
    /// How far the list is scrolled.
    pub top: u64,
    /// How much of it is seen.
    pub height: u32,
    /// How far past each end of that rows are drawn, so that one is there
    /// when it is scrolled to.
    pub beyond: u32,
}

/// The rows to draw, and the room to leave for the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Drawn {
    /// The first row to draw, by its place.
    pub first: usize,
    /// The place just past the last.
    pub end: usize,
    /// The height of the rows before the first.
    pub before: u64,
    /// The height of the rows from `end` on.
    pub after: u64,
    /// The row that Tab reaches, or that is pointed at, where it is not
    /// among them. It is drawn all the same, at its own [`top`](List::top):
    /// a row that has the focus and is taken out of the page drops the focus
    /// to the top of it, and `aria-activedescendant` that names no element
    /// says nothing.
    pub kept: Option<usize>,
}

/// The row that is gone to.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Move {
    /// Its key.
    pub key: String,
    /// The `id` of its element.
    pub id: String,
    /// Whether the browser's focus goes to that element. Where it does not,
    /// the element that has it names the row by [`List::holder`].
    pub focus: bool,
}

/// What a step through a list came to.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Walked {
    /// The row it goes to.
    To(Move),
    /// It leads past this end of the list, where nothing is active that was
    /// not. A page may move the focus on from here, as from the first row to
    /// the field above it. A list with no rows is past its end at once.
    Past(Edge),
}

impl Walked {
    /// What `step` came to, where it went to `moved` or nowhere.
    fn of(step: Step, moved: Option<Move>) -> Self {
        moved.map_or(Self::Past(step.towards()), Self::To)
    }

    /// The row that is gone to, for a page that stays at an end.
    #[must_use]
    pub fn moved(self) -> Option<Move> {
        match self {
            Self::To(moved) => Some(moved),
            Self::Past(_) => None,
        }
    }
}

/// What came of rows that changed.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Changed {
    /// How far the list is to be scrolled for what was seen to stay where it
    /// was.
    pub top: u64,
    /// The row that is active in the place of one that is gone. Where the
    /// focus was on that one, it goes here.
    pub moved: Option<Move>,
    /// Whether the active row is gone and none is left to take its place, so
    /// that the focus goes where the caller's [`Plan`](crate::Plan) says.
    pub emptied: bool,
}

/// A list of rows, each known by a key of its own.
///
/// It holds which row is active, which is chosen, and how high each is, all
/// by the row's key: rows may be filtered, put in another order, added and
/// taken away, and what was active stays so.
///
/// Asking which rows to draw, taking a step and measuring a row cost the
/// same in a list of a hundred thousand as in one of ten, a walk with Shift
/// over all of them too. Only [`new`](Self::new), [`change`](Self::change)
/// and [`chosen`](Self::chosen) pass over all the rows, and
/// [`toggle`](Self::toggle) over those that were walked with Shift since it
/// last did.
///
/// A key that is chosen is held until it is let go of, whether its row is in
/// the list or not, and [`choose`](Self::choose) lets go of every other.
#[derive(Debug, Clone)]
pub struct List {
    id: String,
    role: Role,
    axis: Axis,
    direction: Direction,
    focus: Focus,
    guess: u64,
    keys: Vec<String>,
    places: Places,
    heights: Heights,
    active: Option<usize>,
    several: bool,
    /// The rows that are chosen, beside those that were walked over.
    chosen: HashSet<String>,
    /// The rows that were walked over with Shift and stay chosen, beside
    /// those the person is walking over.
    walks: Walks,
    /// The row that choosing began at, while Shift walks on from it: the
    /// rows from it to the active one are chosen too.
    began: Option<usize>,
}

/// The height `height` as it is held: one at least, so that a row that is
/// not laid out yet does not bring every row after it into view.
fn held(height: u32) -> u64 {
    u64::from(height.clamp(1, MOST_HEIGHT))
}

/// The place of each of `keys`, or a refusal of what is no list.
fn places(keys: &[String]) -> Result<Places, Error> {
    if keys.len() > MOST_ROWS {
        return Err(Error::new(Kind::Many, None));
    }
    Places::new(keys, RandomState::new()).map_err(|at| Error::new(Kind::Twice, Some(at)))
}

impl List {
    /// The list whose element has the id `id`, of the rows `keys`, one below
    /// the other, walked with the focus on the row itself. A row is taken to
    /// be `guess` high until it is measured.
    ///
    /// # Errors
    ///
    /// [`Kind::Twice`] where two rows have one key, and [`Kind::Many`] where
    /// there are more than [`MOST_ROWS`].
    pub fn new(id: &str, role: Role, keys: Vec<String>, guess: u32) -> Result<Self, Error> {
        let guess = held(guess);
        Ok(Self {
            id: id.to_owned(),
            role,
            axis: Axis::Vertical,
            direction: Direction::Ltr,
            focus: Focus::Roving,
            guess,
            places: places(&keys)?,
            heights: Heights::new(vec![guess; keys.len()]),
            keys,
            active: None,
            several: false,
            chosen: HashSet::new(),
            walks: Walks::default(),
            began: None,
        })
    }

    /// With its rows side by side, shown in `direction`: a height is then a
    /// width, and the arrows left and right walk it.
    #[must_use]
    pub const fn horizontal(mut self, direction: Direction) -> Self {
        self.axis = Axis::Horizontal;
        self.direction = direction;
        self
    }

    /// With the browser's focus where `focus` says.
    #[must_use]
    pub const fn focus(mut self, focus: Focus) -> Self {
        self.focus = focus;
        self
    }

    /// Its rows' keys, in their order.
    #[must_use]
    pub fn keys(&self) -> &[String] {
        &self.keys
    }

    /// The place of the row `key`, from nought.
    #[must_use]
    pub fn place(&self, key: &str) -> Option<usize> {
        self.places.of(&self.keys, key)
    }

    /// The key of the active row, where one is.
    #[must_use]
    pub fn active(&self) -> Option<&str> {
        self.active.and_then(|at| self.key(at))
    }

    fn key(&self, at: usize) -> Option<&str> {
        self.keys.get(at).map(String::as_str)
    }

    /// The row Tab reaches: the active one, and else the first, so that a
    /// list that has rows can always be gone into. A list that is pointed
    /// into has none.
    fn stop(&self) -> Option<usize> {
        match self.focus {
            Focus::Roving => self.active.or(Some(0)).filter(|at| *at < self.keys.len()),
            Focus::Pointed => None,
        }
    }

    /// Says how high the row `key` is, as it was measured. Answers whether
    /// that changed anything, so that the rows are drawn again.
    pub fn measure(&mut self, key: &str, height: u32) -> bool {
        let height = held(height);
        match self.place(key) {
            Some(at) if self.heights.of(at) != height => {
                self.heights.set(at, height);
                true
            }
            _ => false,
        }
    }

    /// The height of all the rows.
    #[must_use]
    pub fn height(&self) -> u64 {
        self.heights.total()
    }

    /// How far down the list the row `key` starts.
    #[must_use]
    pub fn top(&self, key: &str) -> Option<u64> {
        self.place(key).map(|at| self.heights.before(at))
    }

    /// The rows to draw for `view`: those in it and `beyond` it, and the one
    /// Tab reaches or that is pointed at. There are at most [`MOST_DRAWN`],
    /// and that one: those in the view come before those beyond it, and
    /// where there are more in it, those at its top.
    #[must_use]
    pub fn draw(&self, view: &View) -> Drawn {
        let beyond = u64::from(view.beyond);
        let from = view.top.saturating_sub(beyond);
        let bottom = view.top.saturating_add(u64::from(view.height));
        let to = bottom.saturating_add(beyond);
        let seen = self.heights.at(view.top);
        let past = self.heights.at(bottom).saturating_add(1);
        let until = self.heights.at(to).saturating_add(1);
        // What the view leaves of the most is shared by its two sides, and
        // one that needs less than half leaves the rest to the other.
        let half = MOST_DRAWN.saturating_sub(past.saturating_sub(seen)) / 2;
        let least = until
            .saturating_sub(MOST_DRAWN)
            .min(seen.saturating_sub(half));
        let first = self.heights.at(from).max(least);
        let end = until
            .min(first.saturating_add(MOST_DRAWN))
            .min(self.keys.len());
        let kept = self.stop().or(self.active);
        Drawn {
            first,
            end,
            before: self.heights.before(first),
            after: self.height().saturating_sub(self.heights.before(end)),
            kept: kept.filter(|at| !(first..end).contains(at)),
        }
    }

    /// Makes the row at `at` the active one. The rows that were chosen on
    /// the way to another stay so, and choosing begins anew.
    fn activate(&mut self, at: usize) -> Option<Move> {
        if self.active != Some(at) {
            self.settle();
        }
        self.arrive(at)
    }

    /// Makes the row at `at` the active one, whatever is being chosen.
    fn arrive(&mut self, at: usize) -> Option<Move> {
        let key = self.key(at)?.to_owned();
        self.active = Some(at);
        Some(Move {
            id: id(&self.id, &key),
            key,
            focus: self.focus == Focus::Roving,
        })
    }

    /// Makes the row `key` the active one, as when a person presses on it or
    /// the focus came to it. Nothing where there is no such row.
    pub fn go(&mut self, key: &str) -> Option<Move> {
        self.place(key).and_then(|at| self.activate(at))
    }

    /// The place `step` leads to from the active row, or nothing where it
    /// leads past an end.
    fn leads(&self, step: Step, page: u32) -> Option<usize> {
        let last = self.keys.len().checked_sub(1)?;
        let page = u64::from(page);
        match (step, self.active) {
            (Step::Last, _) => Some(last),
            (Step::First, _) | (_, None) => Some(0),
            (Step::Previous, Some(at)) => at.checked_sub(1),
            (Step::Next, Some(at)) => at.checked_add(1).filter(|to| *to <= last),
            (Step::PageBack, Some(at)) => {
                let top = self.heights.before(at).saturating_sub(page);
                at.checked_sub(1).map(|to| self.heights.at(top).min(to))
            }
            (Step::PageOn, Some(at)) => {
                let top = self.heights.before(at).saturating_add(page);
                let to = at.checked_add(1).filter(|to| *to <= last);
                to.map(|to| self.heights.at(top).max(to))
            }
        }
    }

    /// Takes `step` from the active row, where `page` is how much of the
    /// list is seen. It goes at least one row by a page, and says so where
    /// it leads past an end. From a list in which none is active it goes to
    /// the last row by [`Step::Last`], and to the first by any other.
    ///
    /// It is what a key does, and what an application asks for after an
    /// action: one that saves a row and goes on takes [`Step::Next`].
    pub fn step(&mut self, step: Step, page: u32) -> Walked {
        let to = self.leads(step, page);
        Walked::of(step, to.and_then(|at| self.activate(at)))
    }

    /// Takes `step` from the row `key`, which need not be in the list: one
    /// that was open, and that a filter took out as it was changed. `order`
    /// is the keys of all the rows in their order, those a filter took out
    /// among them.
    ///
    /// From one that is not in the list the step goes to the nearest row on
    /// its way that is, by a page too, and passes none over. Only then is
    /// `order` gone through. From one that `order` has not either it is
    /// taken from the active row.
    pub fn step_from(&mut self, key: &str, order: &[String], step: Step, page: u32) -> Walked {
        let to_an_end = matches!(step, Step::First | Step::Last);
        if self.go(key).is_some() || to_an_end {
            return self.step(step, page);
        }
        let Some(from) = order.iter().position(|one| one == key) else {
            return self.step(step, page);
        };
        let nearest = match step.towards() {
            Edge::Start => {
                let mut before = order.iter().take(from).rev();
                before.find_map(|one| self.place(one))
            }
            Edge::End => order.iter().skip(from).find_map(|one| self.place(one)),
        };
        Walked::of(step, nearest.and_then(|at| self.activate(at)))
    }

    /// Answers what was `pressed`, where it is a key that walks this list.
    /// With Shift it chooses the rows it walks over, as
    /// [`step_choosing`](Self::step_choosing) does, and is none of the
    /// list's where [several](Self::several) may not be chosen.
    pub fn press(&mut self, pressed: impl Into<Pressed>, page: u32) -> Option<Walked> {
        let Pressed { key, shift } = pressed.into();
        let step = Step::of(key, self.axis, self.direction)?;
        match (shift, self.several) {
            (false, _) => Some(self.step(step, page)),
            (true, true) => Some(self.step_choosing(step, page)),
            (true, false) => None,
        }
    }

    /// How far the list is to be scrolled for the active row to be seen
    /// whole, where it is not. One higher than the view is seen from its
    /// top.
    #[must_use]
    pub fn reveal(&self, view: &View) -> Option<u64> {
        let at = self.active?;
        let top = self.heights.before(at);
        let bottom = top.saturating_add(self.heights.of(at));
        let least = bottom.saturating_sub(u64::from(view.height));
        let to = view.top.max(least).min(top);
        (to != view.top).then_some(to)
    }

    /// Gives the list the rows `keys`, while it is scrolled to `top`.
    ///
    /// Each row that stays keeps its height, and the active one stays so.
    /// One that is gone hands it to its neighbour: the next row after it
    /// that stays, or else the nearest before it, or else the first row
    /// there is. What was at the top of the view stays there by the same
    /// rule.
    ///
    /// # Errors
    ///
    /// As [`new`](Self::new), and the list stays as it was.
    pub fn change(&mut self, keys: Vec<String>, top: u64) -> Result<Changed, Error> {
        let places = places(&keys)?;
        let heights = keys
            .iter()
            .map(|key| self.place(key).map_or(self.guess, |at| self.heights.of(at)));
        let heights = Heights::new(heights.collect());

        let seen = self.heights.at(top);
        let into = top.saturating_sub(self.heights.before(seen));
        let held = heir(&self.keys, seen, |key| places.of(&keys, key));
        let top = held.map_or(0, |(at, itself)| {
            let into = if itself { into } else { 0 };
            heights.before(at).saturating_add(into)
        });

        self.keep();
        let heir = self
            .active
            .map(|at| heir(&self.keys, at, |key| places.of(&keys, key)));
        self.keys = keys;
        self.places = places;
        self.heights = heights;
        self.active = None;
        let mut moved = None;
        if let Some(heir) = heir {
            let (at, itself) = heir.unwrap_or((0, false));
            moved = self.activate(at).filter(|_| !itself);
        }
        Ok(Changed {
            top,
            moved,
            emptied: heir.is_some() && self.active.is_none(),
        })
    }

    /// The attributes of the list's own element.
    #[must_use]
    pub fn attributes(&self) -> Vec<Attribute> {
        // A plain list has no line in ARIA.
        let plain = matches!(self.role, Role::List | Role::Links);
        let axis = (!plain).then(|| self.axis.name().to_owned());
        let mut list = vec![
            has("id", &self.id),
            has("role", self.role.list()),
            may("aria-orientation", axis),
        ];
        if self.role == Role::Listbox {
            let several = self.several.then(|| "true".to_owned());
            list.push(may("aria-multiselectable", several));
        }
        list
    }

    /// The attributes of the element that keeps the browser's focus while
    /// the list is [`Pointed`](Focus::Pointed) into, a text field beside it
    /// or the list's own.
    #[must_use]
    pub fn holder(&self) -> Vec<Attribute> {
        let active = self.active().map(|key| id(&self.id, key));
        vec![
            has("aria-controls", &self.id),
            may("aria-activedescendant", active),
        ]
    }

    /// The attributes of the element of the row `key`. Its place and how
    /// many there are are among them, since a screen reader counts the rows
    /// that are drawn and no others. In a list of [`Role::Links`] what is
    /// gone to is the link within, and has its attributes from
    /// [`link`](Self::link).
    #[must_use]
    pub fn row(&self, key: &str) -> Option<Vec<Attribute>> {
        let at = self.place(key)?;
        let mut row = vec![
            has("role", self.role.row()),
            has("aria-posinset", &at.saturating_add(1).to_string()),
            has("aria-setsize", &self.keys.len().to_string()),
        ];
        if self.role != Role::Links {
            row.extend(self.reached(at, key));
        }
        if self.role == Role::Listbox {
            row.push(says("aria-selected", self.is_chosen(key)));
        }
        Some(row)
    }

    /// The attributes of the link or the button within the row `key`, in a
    /// list of [`Role::Links`]. It has no role among them, so that it stays
    /// what it is.
    #[must_use]
    pub fn link(&self, key: &str) -> Option<Vec<Attribute>> {
        let at = self.place(key).filter(|_| self.role == Role::Links)?;
        Some(self.reached(at, key).into())
    }

    /// The attributes by which the element of the row `key`, at `at`, is
    /// gone to.
    fn reached(&self, at: usize, key: &str) -> [Attribute; 2] {
        let tab = match self.focus {
            Focus::Roving => Some(if self.stop() == Some(at) { "0" } else { "-1" }),
            Focus::Pointed => None,
        };
        [
            has("id", &id(&self.id, key)),
            may("tabindex", tab.map(str::to_owned)),
        ]
    }
}

/// Who takes the place of the row at `at` of `keys` among other rows, where
/// `place` is the place a key has there, and whether it is that row itself:
/// it, or the next after it that is there, or else the nearest before it.
fn heir(
    keys: &[String],
    at: usize,
    place: impl Fn(&str) -> Option<usize>,
) -> Option<(usize, bool)> {
    let after = keys.iter().enumerate().skip(at);
    let before = keys.iter().enumerate().take(at).rev();
    let mut rows = after.chain(before);
    rows.find_map(|(from, key)| place(key).map(|to| (to, from == at)))
}
