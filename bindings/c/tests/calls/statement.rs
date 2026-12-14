//! `statement`: the formats and the options, which the vectors do not ask
//! of alone, answered as the bridge answers them.

use lunarlight_bridge::statement as bridge;
use lunarlight_c::statement::{
    lunarlight_statement_check_options, lunarlight_statement_format, lunarlight_statement_formats,
};

use super::surface::checked;
use super::surface::statement::{detect, read_statements};
use super::{NOT_UTF8, answered};

#[test]
fn the_formats_and_the_options_are_the_bridge_s() {
    assert_eq!(
        answered(|out, failure| lunarlight_statement_formats(out, failure)),
        Ok(bridge::formats())
    );
    for name in ["mt940", "pdf"] {
        let format = answered(|out, failure| {
            // SAFETY: the name is lent for the call.
            unsafe { lunarlight_statement_format(name.as_ptr(), name.len(), out, failure) }
        });
        assert_eq!(format, bridge::format(name));
    }
    for options in [r#"{ "year": 2026 }"#, "[]", r#"{ "year": "soon" }"#] {
        let checked = checked(|failure| {
            // SAFETY: the options are lent for the call.
            unsafe { lunarlight_statement_check_options(options.as_ptr(), options.len(), failure) }
        });
        assert_eq!(checked, bridge::check_options(options));
    }
    assert_eq!(detect(b"nothing"), bridge::detect(b"nothing"));
    assert_eq!(
        read_statements(b"x", "{"),
        bridge::read_statements(b"x", "{")
    );
    assert_eq!(
        read_statements(b"x", "{}"),
        bridge::read_statements(b"x", "{}")
    );
    let unread = checked(|failure| {
        // SAFETY: the options are lent for the call.
        unsafe { lunarlight_statement_check_options(NOT_UTF8.as_ptr(), 2, failure) }
    });
    assert_eq!(unread.unwrap_err().message, "the text is not UTF-8");
}
