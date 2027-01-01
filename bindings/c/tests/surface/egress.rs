//! The bridge's `egress` module, through the C ABI.

use lunarlight_c::egress::{
    LunarlightEgress, lunarlight_egress_dialing, lunarlight_egress_free, lunarlight_egress_new,
    lunarlight_egress_opening, lunarlight_egress_ranges,
};

use super::secret::{Secret, handles};
use super::{Failure, Owned, Step, called, stepped, text};

/// The ranges a policy refuses as internal.
pub fn internal_ranges() -> String {
    text(called(|out, failure| lunarlight_egress_ranges(out, failure)).unwrap())
}

/// A policy of where a connection may be made.
pub struct Egress(pub Owned<LunarlightEgress>);

impl Egress {
    pub fn new(policy: &str) -> Result<Self, Failure> {
        called(|out, failure| {
            // SAFETY: the policy is lent for the call.
            unsafe { lunarlight_egress_new(policy.as_ptr(), policy.len(), out, failure) }
        })
        .map(|made| Self(Owned::new(made, lunarlight_egress_free)))
    }

    pub fn dialing(&self, dial: &str, secrets: &[&Secret]) -> Step<String> {
        let handles = handles(secrets);
        stepped(
            |out, task, failure| {
                // SAFETY: the dial and the handles are lent for the call.
                unsafe {
                    lunarlight_egress_dialing(
                        self.0.lent(),
                        dial.as_ptr(),
                        dial.len(),
                        handles.as_ptr(),
                        handles.len(),
                        out,
                        task,
                        failure,
                    )
                }
            },
            |answer| answer,
        )
    }

    pub fn opening(&self, handshake: &str, secrets: &[&Secret]) -> Step<String> {
        let handles = handles(secrets);
        stepped(
            |out, task, failure| {
                // SAFETY: the handshake and the handles are lent for the
                // call.
                unsafe {
                    lunarlight_egress_opening(
                        self.0.lent(),
                        handshake.as_ptr(),
                        handshake.len(),
                        handles.as_ptr(),
                        handles.len(),
                        out,
                        task,
                        failure,
                    )
                }
            },
            |answer| answer,
        )
    }
}
