//! A policy's calls lent a null.

use super::super::surface::Out;
use super::super::unheld;
use super::{NO_SECRETS, NOTHING, unplaced};

#[cfg(feature = "egress")]
#[test]
fn a_policy_refuses_a_null_and_frees_one() {
    use lunarlight_c::egress::{
        lunarlight_egress_dialing, lunarlight_egress_free, lunarlight_egress_new,
        lunarlight_egress_opening, lunarlight_egress_ranges,
    };

    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_egress_new(NOTHING, 0, None, failure) }
    });
    let mut task = Out::uninit();
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe {
            lunarlight_egress_dialing(
                None,
                NOTHING,
                0,
                NO_SECRETS,
                0,
                None,
                Some(&mut task),
                failure,
            )
        }
    });
    let mut out = Out::uninit();
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe {
            lunarlight_egress_dialing(
                None,
                NOTHING,
                0,
                NO_SECRETS,
                0,
                Some(&mut out),
                None,
                failure,
            )
        }
    });
    let mut task = Out::uninit();
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe {
            lunarlight_egress_opening(
                None,
                NOTHING,
                0,
                NO_SECRETS,
                0,
                None,
                Some(&mut task),
                failure,
            )
        }
    });
    let mut out = Out::uninit();
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe {
            lunarlight_egress_opening(
                None,
                NOTHING,
                0,
                NO_SECRETS,
                0,
                Some(&mut out),
                None,
                failure,
            )
        }
    });

    unplaced(|failure| lunarlight_egress_ranges(None, failure));

    let mut task = Out::uninit();
    unheld("the policy", |out, failure| {
        // SAFETY: nothing is lent.
        unsafe {
            lunarlight_egress_dialing(
                None,
                NOTHING,
                0,
                NO_SECRETS,
                0,
                out,
                Some(&mut task),
                failure,
            )
        }
    });
    let mut task = Out::uninit();
    unheld("the policy", |out, failure| {
        // SAFETY: nothing is lent.
        unsafe {
            lunarlight_egress_opening(
                None,
                NOTHING,
                0,
                NO_SECRETS,
                0,
                out,
                Some(&mut task),
                failure,
            )
        }
    });

    lunarlight_egress_free(None);
}
