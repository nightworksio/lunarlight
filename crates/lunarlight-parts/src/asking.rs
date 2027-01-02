//! An answer that is asked for while a person types.

/// How far an answer is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum State {
    /// Nothing was typed.
    Idle,
    /// A text is being typed, and is asked about once the person pauses.
    Waiting,
    /// It was asked about, and the answer is not there.
    Checking,
    /// The answer is there.
    Checked,
    /// No answer came: nobody knows whether the text is right.
    Failed,
}

impl State {
    /// Every state.
    pub const ALL: [Self; 5] = [
        Self::Idle,
        Self::Waiting,
        Self::Checking,
        Self::Checked,
        Self::Failed,
    ];

    /// The state's name, in lower case.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Waiting => "waiting",
            Self::Checking => "checking",
            Self::Checked => "checked",
            Self::Failed => "failed",
        }
    }
}

lunarlight_named::named!(State);

/// What is to be done. Whoever holds the [`Asking`] does it: nothing is
/// sent, and no time is waited, here.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct Does {
    /// The question to drop, by its number: its answer is not wanted, and a
    /// client that can cancel it does.
    pub drops: Option<u64>,
    /// The question to ask: its number, and the text it is about.
    pub asks: Option<(u64, String)>,
    /// The state to read aloud.
    pub says: Option<State>,
}

/// A text that is typed, the question that is out about it, and the last
/// good answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asking<A> {
    pause_ms: u64,
    state: State,
    text: String,
    due_ms: Option<u64>,
    out: Option<u64>,
    asked: u64,
    good: Option<(String, A)>,
    said: State,
}

impl<A> Asking<A> {
    /// Nothing typed, nothing asked. A text is asked about once nothing was
    /// typed for `pause_ms` milliseconds.
    #[must_use]
    pub const fn new(pause_ms: u64) -> Self {
        Self {
            pause_ms,
            state: State::Idle,
            text: String::new(),
            due_ms: None,
            out: None,
            asked: 0,
            good: None,
            said: State::Idle,
        }
    }

    /// How far the answer to the text is.
    #[must_use]
    pub const fn state(&self) -> State {
        self.state
    }

    /// The last answer there was and the text it is about, to be shown until
    /// a newer one is there. It is the answer to what is typed where
    /// [`state`](Self::state) is [`State::Checked`], and an older one's
    /// otherwise.
    #[must_use]
    pub fn good(&self) -> Option<(&str, &A)> {
        self.good
            .as_ref()
            .map(|(text, answer)| (text.as_str(), answer))
    }

    /// When [`tick`](Self::tick) has something to do, where it will.
    #[must_use]
    pub const fn due_ms(&self) -> Option<u64> {
        self.due_ms
    }

    /// The field holds `text` at `now_ms`. A question that is out is
    /// dropped, and the text is asked about once the person pauses. The same
    /// text again changes nothing.
    pub fn typed(&mut self, text: &str, now_ms: u64) -> Does {
        if self.state != State::Idle && self.text == text {
            return Does::default();
        }
        text.clone_into(&mut self.text);
        self.wait(now_ms.saturating_add(self.pause_ms))
    }

    /// Asks about the same text once more, at `now_ms` already, as a person
    /// may after a question that failed.
    pub fn again(&mut self, now_ms: u64) -> Does {
        let drops = self.wait(now_ms).drops;
        Does {
            drops,
            ..self.tick(now_ms)
        }
    }

    fn wait(&mut self, until_ms: u64) -> Does {
        self.due_ms = Some(until_ms);
        self.state = State::Waiting;
        Does {
            drops: self.out.take(),
            ..Does::default()
        }
    }

    /// Asks the question that is due at `now_ms`, where one is.
    pub fn tick(&mut self, now_ms: u64) -> Does {
        if self.due_ms.is_none_or(|due| now_ms < due) {
            return Does::default();
        }
        self.due_ms = None;
        self.asked = self.asked.saturating_add(1);
        self.out = Some(self.asked);
        Does {
            asks: Some((self.asked, self.text.clone())),
            ..self.enter(State::Checking)
        }
    }

    /// The question `number` was answered by `answer`. An answer to one that
    /// was dropped is passed over, whenever it comes.
    pub fn answered(&mut self, number: u64, answer: A) -> Does {
        if self.out != Some(number) {
            return Does::default();
        }
        self.out = None;
        self.good = Some((self.text.clone(), answer));
        self.enter(State::Checked)
    }

    /// The question `number` was not answered. The last good answer stays.
    pub fn failed(&mut self, number: u64) -> Does {
        if self.out != Some(number) {
            return Does::default();
        }
        self.out = None;
        self.enter(State::Failed)
    }

    /// The field was emptied, or the form closed: nothing is asked, and no
    /// answer is held.
    pub fn clear(&mut self) -> Does {
        let drops = self.out.take();
        *self = Self {
            asked: self.asked,
            ..Self::new(self.pause_ms)
        };
        Does {
            drops,
            ..Does::default()
        }
    }

    /// Comes to `state`, which is read aloud where it is not what was read
    /// last. A person who types on while a question is out hears that it is
    /// being checked once, and then what came of it, and nothing at each
    /// key.
    fn enter(&mut self, state: State) -> Does {
        self.state = state;
        let new = self.said != state;
        self.said = state;
        Does {
            says: new.then_some(state),
            ..Does::default()
        }
    }
}
