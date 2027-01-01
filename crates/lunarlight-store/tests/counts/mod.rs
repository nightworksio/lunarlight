//! The record the tests of records keep, and the calls a scripted store was
//! asked.

use std::sync::Mutex;

use lunarlight_store::{Record, Unfit};

/// A number kept as its decimal digits, and only up to 99.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Count(pub u64);

impl Record for Count {
    fn to_bytes(&self) -> Result<Vec<u8>, Unfit> {
        if self.0 > 99 {
            return Err(Unfit::new("a count has two digits at most"));
        }
        Ok(self.0.to_string().into_bytes())
    }

    fn from_bytes(bytes: &[u8]) -> Result<Self, Unfit> {
        std::str::from_utf8(bytes)
            .ok()
            .and_then(|digits| digits.parse().ok())
            .map(Self)
            .ok_or_else(|| Unfit::new("a count is written in digits"))
    }
}

/// The calls a store was asked, in their order.
#[derive(Default)]
pub struct Calls {
    asked: Mutex<Vec<&'static str>>,
}

impl Calls {
    /// Notes that `call` was asked.
    pub fn note(&self, call: &'static str) {
        self.asked.lock().unwrap().push(call);
    }

    /// The calls since this was last asked.
    pub fn taken(&self) -> Vec<&'static str> {
        std::mem::take(&mut *self.asked.lock().unwrap())
    }
}
