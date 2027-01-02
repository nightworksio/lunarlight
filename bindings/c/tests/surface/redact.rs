//! The bridge's `redact` module, through the C ABI. A text is redacted
//! alone and in a batch of one, and the two answers are held to each
//! other, so every vector of a text holds the batch call too.

use lunarlight_c::redact::learned::{
    LunarlightGate, LunarlightLearned, LunarlightTold, lunarlight_gate_check,
    lunarlight_gate_finds, lunarlight_gate_free, lunarlight_gate_new, lunarlight_gate_redacted,
    lunarlight_learned_crowded, lunarlight_learned_crowded_past, lunarlight_learned_free,
    lunarlight_learned_gate, lunarlight_learned_keep, lunarlight_learned_keep_until_ms,
    lunarlight_learned_many, lunarlight_learned_margin_seconds, lunarlight_learned_new,
    lunarlight_learned_redactor, lunarlight_learned_retained_seconds, lunarlight_learned_sent,
    lunarlight_learned_spelled, lunarlight_learned_told, lunarlight_told_free, lunarlight_told_new,
    lunarlight_told_now_ms, lunarlight_told_set_ms, lunarlight_told_set_none,
};
use lunarlight_c::redact::{
    LunarlightAlike, LunarlightRedactor, LunarlightStream, lunarlight_alike_difference,
    lunarlight_alike_free, lunarlight_alike_new, lunarlight_redact_holds,
    lunarlight_redact_is_reference, lunarlight_redact_spellings, lunarlight_redact_standard,
    lunarlight_redactor_free, lunarlight_redactor_left_out, lunarlight_redactor_new,
    lunarlight_redactor_scan, lunarlight_redactor_stream, lunarlight_redactor_taken,
    lunarlight_redactor_text, lunarlight_redactor_texts, lunarlight_redactor_value,
    lunarlight_stream_finish, lunarlight_stream_free, lunarlight_stream_push,
    lunarlight_stream_report,
};
use serde_json::{Value, json};

use super::secret::{Secret, handed_over, handles};
use super::{Failure, Instant, Owned, bytes, called, checked, text};

/// A redactor, made once from its rules and used for every text.
pub struct Redactor(pub Owned<LunarlightRedactor>);

impl Redactor {
    pub fn new(rules: &str, secrets: &[&Secret]) -> Result<Self, Failure> {
        let handles = handles(secrets);
        called(|out, failure| {
            // SAFETY: the rules and the handles are lent for the call.
            unsafe {
                lunarlight_redactor_new(
                    rules.as_ptr(),
                    rules.len(),
                    handles.as_ptr(),
                    handles.len(),
                    out,
                    failure,
                )
            }
        })
        .map(|made| Self(Owned::new(made, lunarlight_redactor_free)))
    }

    /// `{ "text", "report" }`, which the batch of the one text answers too.
    pub fn text(&self, text: &str) -> String {
        let answer = super::text(
            called(|out, failure| {
                // SAFETY: the text is lent for the call.
                unsafe {
                    lunarlight_redactor_text(self.0.lent(), text.as_ptr(), text.len(), out, failure)
                }
            })
            .unwrap(),
        );
        let batch = json!([text]).to_string();
        let answers = super::text(
            called(|out, failure| {
                // SAFETY: the batch is lent for the call.
                unsafe {
                    lunarlight_redactor_texts(
                        self.0.lent(),
                        batch.as_ptr(),
                        batch.len(),
                        out,
                        failure,
                    )
                }
            })
            .unwrap(),
        );
        let answered: Value = serde_json::from_str(&answer).unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&answers).unwrap(),
            json!([answered])
        );
        answer
    }

    pub fn taken(&self, text: &str) -> Vec<Secret> {
        let taken = called(|out, failure| {
            // SAFETY: the text is lent for the call.
            unsafe {
                lunarlight_redactor_taken(self.0.lent(), text.as_ptr(), text.len(), out, failure)
            }
        });
        handed_over(taken.unwrap())
    }

    pub fn left_out(&self) -> String {
        super::text(
            called(|out, failure| lunarlight_redactor_left_out(self.0.lent(), out, failure))
                .unwrap(),
        )
    }

    pub fn scan(&self, text: &str) -> String {
        let found = called(|out, failure| {
            // SAFETY: the text is lent for the call.
            unsafe {
                lunarlight_redactor_scan(self.0.lent(), text.as_ptr(), text.len(), out, failure)
            }
        });
        super::text(found.unwrap())
    }

    pub fn value(&self, value: &str) -> Result<String, Failure> {
        called(|out, failure| {
            // SAFETY: the value is lent for the call.
            unsafe {
                lunarlight_redactor_value(self.0.lent(), value.as_ptr(), value.len(), out, failure)
            }
        })
        .map(text)
    }

    pub fn stream(&self, longest_line: Option<usize>) -> Stream {
        let made = called(|out, failure| {
            lunarlight_redactor_stream(self.0.lent(), longest_line.as_ref(), out, failure)
        });
        Stream(Owned::new(made.unwrap(), lunarlight_stream_free))
    }
}

/// A chunked scrubber.
pub struct Stream(pub Owned<LunarlightStream>);

impl Stream {
    pub fn push(&mut self, piece: &[u8]) -> Vec<u8> {
        let pushed = called(|out, failure| {
            // SAFETY: the piece is lent for the call.
            unsafe {
                lunarlight_stream_push(self.0.lent_mut(), piece.as_ptr(), piece.len(), out, failure)
            }
        });
        bytes(pushed.unwrap())
    }

    pub fn finish(&mut self) -> Vec<u8> {
        bytes(
            called(|out, failure| lunarlight_stream_finish(self.0.lent_mut(), out, failure))
                .unwrap(),
        )
    }

    pub fn report(&self) -> String {
        text(called(|out, failure| lunarlight_stream_report(self.0.lent(), out, failure)).unwrap())
    }
}

/// What looks for known secrets.
pub struct Gate(pub Owned<LunarlightGate>);

impl Gate {
    pub fn new(secrets: &[&Secret]) -> Result<Self, Failure> {
        let handles = handles(secrets);
        called(|out, failure| {
            // SAFETY: the handles are lent for the call.
            unsafe { lunarlight_gate_new(handles.as_ptr(), handles.len(), out, failure) }
        })
        .map(|made| Self(Owned::new(made, lunarlight_gate_free)))
    }

    pub fn finds(&self, text: &[u8]) -> bool {
        called(|out, failure| {
            // SAFETY: the text is lent for the call.
            unsafe { lunarlight_gate_finds(self.0.lent(), text.as_ptr(), text.len(), out, failure) }
        })
        .unwrap()
    }

    pub fn check(&self, text: &str) -> Result<String, Failure> {
        called(|out, failure| {
            // SAFETY: the text is lent for the call.
            unsafe { lunarlight_gate_check(self.0.lent(), text.as_ptr(), text.len(), out, failure) }
        })
        .map(super::text)
    }

    pub fn redacted(&self, redactor: &Redactor, text: &str) -> Result<String, Failure> {
        called(|out, failure| {
            // SAFETY: the text is lent for the call.
            unsafe {
                lunarlight_gate_redacted(
                    self.0.lent(),
                    redactor.0.lent(),
                    text.as_ptr(),
                    text.len(),
                    out,
                    failure,
                )
            }
        })
        .map(super::text)
    }
}

/// Which values are held to their shape alone.
pub struct Alike(pub Owned<LunarlightAlike>);

impl Alike {
    pub fn new(uuids: bool, hex: &[u32], moments: bool) -> Self {
        let made = called(|out, failure| {
            // SAFETY: the numbers are lent for the call.
            unsafe { lunarlight_alike_new(uuids, hex.as_ptr(), hex.len(), moments, out, failure) }
        });
        Self(Owned::new(made.unwrap(), lunarlight_alike_free))
    }

    pub fn difference(&self, held: &str, taken: &str) -> Result<String, Failure> {
        called(|out, failure| {
            // SAFETY: both values are lent for the call.
            unsafe {
                lunarlight_alike_difference(
                    self.0.lent(),
                    held.as_ptr(),
                    held.len(),
                    taken.as_ptr(),
                    taken.len(),
                    out,
                    failure,
                )
            }
        })
        .map(text)
    }
}

/// Values learned while the process runs.
pub struct Learned(pub Owned<LunarlightLearned>);

impl Learned {
    fn made(made: Option<Box<LunarlightLearned>>) -> Self {
        Self(Owned::new(made, lunarlight_learned_free))
    }

    pub fn new(rules: &str, shortest: u32, secrets: &[&Secret]) -> Result<Self, Failure> {
        let handles = handles(secrets);
        called(|out, failure| {
            // SAFETY: the rules and the handles are lent for the call.
            unsafe {
                lunarlight_learned_new(
                    rules.as_ptr(),
                    rules.len(),
                    shortest,
                    handles.as_ptr(),
                    handles.len(),
                    out,
                    failure,
                )
            }
        })
        .map(Self::made)
    }

    pub fn told(&self, told: &Told) -> Result<Self, Failure> {
        called(|out, failure| lunarlight_learned_told(self.0.lent(), told.0.lent(), out, failure))
            .map(Self::made)
    }

    pub fn margin(&self, seconds: u64) -> Result<Self, Failure> {
        called(|out, failure| {
            lunarlight_learned_margin_seconds(self.0.lent(), seconds, out, failure)
        })
        .map(Self::made)
    }

    pub fn retained(&self, seconds: u64) -> Result<Self, Failure> {
        called(|out, failure| {
            lunarlight_learned_retained_seconds(self.0.lent(), seconds, out, failure)
        })
        .map(Self::made)
    }

    pub fn crowded_past(&self, many: u32) -> Result<Self, Failure> {
        called(|out, failure| lunarlight_learned_crowded_past(self.0.lent(), many, out, failure))
            .map(Self::made)
    }

    pub fn spelled(&self) -> Result<Self, Failure> {
        called(|out, failure| lunarlight_learned_spelled(self.0.lent(), out, failure))
            .map(Self::made)
    }

    pub fn keep(&self, secret: &Secret) -> Result<(), Failure> {
        checked(|failure| lunarlight_learned_keep(self.0.lent(), secret.0.lent(), failure))
    }

    pub fn keep_until(&self, secret: &Secret, expires: Instant) -> Result<(), Failure> {
        checked(|failure| {
            lunarlight_learned_keep_until_ms(
                self.0.lent(),
                secret.0.lent(),
                expires.milliseconds(),
                failure,
            )
        })
    }

    pub fn sent(&self, text: &str, secrets: &[&Secret]) -> Result<(), Failure> {
        let handles = handles(secrets);
        checked(|failure| {
            // SAFETY: the text and the handles are lent for the call.
            unsafe {
                lunarlight_learned_sent(
                    self.0.lent(),
                    text.as_ptr(),
                    text.len(),
                    handles.as_ptr(),
                    handles.len(),
                    failure,
                )
            }
        })
    }

    pub fn many(&self) -> usize {
        called(|out, failure| lunarlight_learned_many(self.0.lent(), out, failure)).unwrap()
    }

    pub fn crowded(&self) -> Option<usize> {
        let mut count = super::Out::uninit();
        let crowded = called(|out, failure| {
            lunarlight_learned_crowded(self.0.lent(), out, Some(&mut count), failure)
        });
        // SAFETY: a call that is done wrote the count beside the flag.
        crowded.unwrap().then(|| unsafe { count.assume_init() })
    }

    pub fn redactor(&self) -> Result<Redactor, Failure> {
        called(|out, failure| lunarlight_learned_redactor(self.0.lent(), out, failure))
            .map(|made| Redactor(Owned::new(made, lunarlight_redactor_free)))
    }

    pub fn gate(&self) -> Result<Gate, Failure> {
        called(|out, failure| lunarlight_learned_gate(self.0.lent(), out, failure))
            .map(|made| Gate(Owned::new(made, lunarlight_gate_free)))
    }
}

/// A clock the host tells the time.
pub struct Told(pub Owned<LunarlightTold>);

impl Told {
    pub fn new() -> Self {
        let made = called(|out, failure| lunarlight_told_new(out, failure));
        Self(Owned::new(made.unwrap(), lunarlight_told_free))
    }

    pub fn set(&self, now: Option<Instant>) {
        checked(|failure| match now {
            Some(now) => lunarlight_told_set_ms(self.0.lent(), now.milliseconds(), failure),
            None => lunarlight_told_set_none(self.0.lent(), failure),
        })
        .unwrap();
    }

    pub fn now(&self) -> Option<Instant> {
        let mut milliseconds = super::Out::uninit();
        let is_told = called(|out, failure| {
            lunarlight_told_now_ms(self.0.lent(), out, Some(&mut milliseconds), failure)
        });
        // SAFETY: a call that is done wrote the milliseconds beside the flag.
        let milliseconds = unsafe { milliseconds.assume_init() };
        is_told.unwrap().then(|| Instant::of(milliseconds).unwrap())
    }
}

pub fn spellings(value: &Secret, either_case: bool) -> Result<Vec<Secret>, Failure> {
    called(|out, failure| lunarlight_redact_spellings(value.0.lent(), either_case, out, failure))
        .map(handed_over)
}

pub fn holds(keys: &str, name: &str) -> Result<bool, Failure> {
    called(|out, failure| {
        // SAFETY: both are lent for the call.
        unsafe {
            lunarlight_redact_holds(
                keys.as_ptr(),
                keys.len(),
                name.as_ptr(),
                name.len(),
                out,
                failure,
            )
        }
    })
}

pub fn is_reference(name: &[u8]) -> bool {
    called(|out, failure| {
        // SAFETY: the name is lent for the call.
        unsafe { lunarlight_redact_is_reference(name.as_ptr(), name.len(), out, failure) }
    })
    .unwrap()
}

/// The names of the shapes that ship, in their order, as JSON.
pub fn standard() -> Result<String, Failure> {
    called(|out, failure| lunarlight_redact_standard(out, failure)).map(text)
}
