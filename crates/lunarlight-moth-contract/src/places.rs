//! The places of a body an answer names, each by its JSON Pointer and why
//! it is there: the keyword of the type's schema it does not meet, or the
//! kind of the route's rule it breaks.

use http::StatusCode;
use lunarlight_json::New;
use lunarlight_moth::FeatureRefusal;

use crate::valid::{
    ERRORS, ERRORS_CUT, INVALID, Invalid, MOST_PLACES, MOST_PLACES_BYTES, POINTER, REASON,
};

/// What holds a body to more than JSON, and so says why a place is named.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum By {
    /// The schema of its type.
    Schema,
    /// The rules of its route.
    Rules,
}

/// The places of one answer, [`MOST_PLACES`] at most, written in
/// [`MOST_PLACES_BYTES`] at most.
#[derive(Default)]
pub(crate) struct Places {
    written: Vec<String>,
    bytes: usize,
    cut: bool,
}

impl Places {
    /// Names the place `pointer` for `reason`, or says the places are cut
    /// where it does not fit. The first that does not fit ends them.
    pub(crate) fn add(&mut self, pointer: &str, reason: &str) {
        if self.cut || self.written.len() == MOST_PLACES {
            self.cut = true;
            return;
        }
        let one = New::Object(vec![
            (POINTER, New::String(pointer)),
            (REASON, New::String(reason)),
        ])
        .compact();
        // Each place and the comma or the bracket after it.
        self.bytes = self.bytes.saturating_add(one.len()).saturating_add(1);
        if self.bytes >= MOST_PLACES_BYTES {
            self.cut = true;
        } else {
            self.written.push(one);
        }
    }

    /// Says that there are more places than are named.
    pub(crate) const fn cut(&mut self) {
        self.cut = true;
    }

    /// Whether there are more places than are named.
    pub(crate) const fn is_cut(&self) -> bool {
        self.cut
    }

    /// How many places are named.
    pub(crate) const fn named(&self) -> usize {
        self.written.len()
    }

    /// Whether no place is off: none is named, and none was left out.
    pub(crate) const fn is_empty(&self) -> bool {
        self.written.is_empty() && !self.cut
    }

    /// The refusal of a body that `by` holds to be off at these places.
    pub(crate) fn refusal(&self, by: By) -> FeatureRefusal {
        let refused = Invalid::new(self.named(), self.cut, by);
        let places = format!("[{}]", self.written.join(","));
        let [what, means, todo] = match by {
            By::Schema => [
                "The request's body is not of the type the route reads.",
                "Nothing was done: the body was refused before the route read it.",
                "Mend each place the answer names in `errors`, by the keyword it does not meet, and send the request again.",
            ],
            By::Rules => [
                "The request's body breaks a rule of the route.",
                "Nothing was done with the body.",
                "Mend each place the answer names in `errors`, by the rule it breaks, and send the request again.",
            ],
        };
        let refused = FeatureRefusal::new(refused, INVALID, StatusCode::UNPROCESSABLE_ENTITY)
            .explained(what, means, todo);
        placed(refused, &New::Raw(&places), self.cut)
    }
}

/// `refused`, naming in its document the `places` a body is off at, and
/// whether there are more than those.
pub(crate) fn placed(refused: FeatureRefusal, places: &New<'_>, cut: bool) -> FeatureRefusal {
    // Neither name is one a document writes itself, which a test holds, and
    // a refusal is answered without them sooner than not at all.
    let named = refused.clone().member(ERRORS, places);
    let named = named.and_then(|refused| refused.member(ERRORS_CUT, &New::Bool(cut)));
    named.unwrap_or(refused)
}

#[cfg(test)]
mod tests;
