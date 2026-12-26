//! `Lunarlight\Http\HttpDate`: the dates HTTP and mail write, read one way
//! for every component that reads one.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use jiff::Timestamp;

use crate::thrown::made_by_factories;
use crate::time;

/// The readers of a date, as a `DateTimeImmutable` in UTC, and the writer
/// of one. A date names a second, and so does what it is read as.
#[php_class]
#[php(name = "Lunarlight\\Http\\HttpDate")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct HttpDate;

#[php_impl]
impl HttpDate {
    /// The moment `text` names as an HTTP date, the form every sender
    /// writes (RFC 9110, section 5.6.7), with what RFC 5322 also allows of
    /// it, or `null` where it names none. The weekday has to be one, but
    /// is not held against the date: services copy examples that name the
    /// wrong one.
    ///
    /// # Errors
    ///
    /// Whatever PHP throws for the date, which it does not.
    pub fn read(text: &str) -> Result<Option<Zval>, PhpException> {
        lunarlight_http::http_date(text).map(time::date).transpose()
    }

    /// The second `seconds` since 1970, as `getTimestamp()` answers it, as
    /// an HTTP date (RFC 9110, section 5.6.7), in the one form a sender may
    /// write, or `null` where it is before the year 0 or past the last
    /// moment that is read, at the end of the year 9999.
    pub fn write(seconds: i64) -> Option<String> {
        let at = Timestamp::from_second(seconds).ok()?;
        lunarlight_http::write_http_date(at)
    }

    /// The moment `text` names as a date of RFC 5322, as mail and RSS write
    /// one, or `null` where it names none.
    ///
    /// # Errors
    ///
    /// As `read()`.
    pub fn mail(text: &str) -> Result<Option<Zval>, PhpException> {
        lunarlight_http::mail_date(text).map(time::date).transpose()
    }
}
