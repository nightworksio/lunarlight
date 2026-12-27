//! `Lunarlight\Problem\Remedy` and `Step`, what a problem says beyond its
//! explanation, with `State` and `Came`, the words they are said in.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

/// Where a problem stands with respect to being put right, by the word every
/// language spells it with.
#[php_enum]
#[php(name = "Lunarlight\\Problem\\State")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// The reader can put it right, where they read of it: the default.
    #[php(value = "actionable")]
    Actionable,
    /// The reader has to act, somewhere else.
    #[php(value = "guided")]
    Guided,
    /// Whatever raised it can put it right itself, once it is told to.
    #[php(value = "remediable")]
    Remediable,
    /// Nobody knows what puts it right, and what to do says whom to ask.
    #[php(value = "unknown")]
    Unknown,
    /// The reader said that they know, and it is not shown again until it
    /// comes back.
    #[php(value = "suppressed")]
    Suppressed,
}

impl State {
    /// The crate's state this case is.
    pub(crate) const fn read(self) -> lunarlight_problem::State {
        match self {
            Self::Actionable => lunarlight_problem::State::Actionable,
            Self::Guided => lunarlight_problem::State::Guided,
            Self::Remediable => lunarlight_problem::State::Remediable,
            Self::Unknown => lunarlight_problem::State::Unknown,
            Self::Suppressed => lunarlight_problem::State::Suppressed,
        }
    }

    /// The case the crate's state is.
    pub(crate) const fn of(state: lunarlight_problem::State) -> Self {
        match state {
            lunarlight_problem::State::Actionable => Self::Actionable,
            lunarlight_problem::State::Guided => Self::Guided,
            lunarlight_problem::State::Remediable => Self::Remediable,
            lunarlight_problem::State::Unknown => Self::Unknown,
            lunarlight_problem::State::Suppressed => Self::Suppressed,
        }
    }
}

/// What a step came to, by the word every language spells it with.
#[php_enum]
#[php(name = "Lunarlight\\Problem\\Came")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Came {
    /// It was done.
    #[php(value = "done")]
    Done,
    /// It was left out, as it did not have to be done.
    #[php(value = "skipped")]
    Skipped,
    /// It was begun and not done.
    #[php(value = "failed")]
    Failed,
    /// One before it failed, so it was not begun.
    #[php(value = "not_reached")]
    NotReached,
}

impl Came {
    /// The crate's word this case is.
    const fn read(self) -> lunarlight_problem::Came {
        match self {
            Self::Done => lunarlight_problem::Came::Done,
            Self::Skipped => lunarlight_problem::Came::Skipped,
            Self::Failed => lunarlight_problem::Came::Failed,
            Self::NotReached => lunarlight_problem::Came::NotReached,
        }
    }

    /// The case the crate's word is.
    const fn of(came: lunarlight_problem::Came) -> Self {
        match came {
            lunarlight_problem::Came::Done => Self::Done,
            lunarlight_problem::Came::Skipped => Self::Skipped,
            lunarlight_problem::Came::Failed => Self::Failed,
            lunarlight_problem::Came::NotReached => Self::NotReached,
        }
    }
}

/// One thing a problem's reader can do about it.
#[php_class]
#[php(name = "Lunarlight\\Problem\\Remedy")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Remedy(pub(super) lunarlight_problem::Remedy);

#[php_impl]
impl Remedy {
    /// The remedy `action`, phrased as something to do, and the `place` it
    /// is done, where that helps: a command, a page or a setting, for the
    /// reader to see. Any credential in the place is withheld.
    pub fn __construct(action: &str, place: Option<&str>) -> Self {
        let remedy = lunarlight_problem::Remedy::new(action);
        Self(match place {
            Some(place) => remedy.at(place),
            None => remedy,
        })
    }

    /// What to do.
    #[php(getter)]
    pub fn get_action(&self) -> String {
        self.0.action().to_owned()
    }

    /// Where it is done, where the remedy names it.
    #[php(getter)]
    pub fn get_place(&self) -> Option<String> {
        self.0.place().map(str::to_owned)
    }
}

/// One step of work that a problem ended part-way, with what it came to.
#[php_class]
#[php(name = "Lunarlight\\Problem\\Step")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Step(pub(super) lunarlight_problem::Step);

#[php_impl]
impl Step {
    /// The step `name`, which `came` to that, `because` of what a word of
    /// the application's own says, and `lasting` where it reached somewhere
    /// that going back does not undo.
    #[php(defaults(lasting = false))]
    pub fn __construct(name: &str, came: Came, because: Option<&str>, lasting: bool) -> Self {
        let mut step = lunarlight_problem::Step::new(name, came.read());
        if let Some(word) = because {
            step = step.because(word);
        }
        Self(if lasting { step.lasting() } else { step })
    }

    /// What the step is called.
    #[php(getter)]
    pub fn get_name(&self) -> String {
        self.0.name().to_owned()
    }

    /// What it came to.
    #[php(getter)]
    pub fn get_came(&self) -> Came {
        Came::of(self.0.came())
    }

    /// Why it came to that, where it says so.
    #[php(getter)]
    pub fn get_because(&self) -> Option<String> {
        self.0.reason().map(str::to_owned)
    }

    /// Whether what it did lasts.
    #[php(getter)]
    pub fn get_lasting(&self) -> bool {
        self.0.lasts()
    }
}
