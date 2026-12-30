//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// A cron expression says when something runs, in five fields apart by spaces. It opens the sentence that says what is wrong with the field.
pub(crate) const fn field_minute() -> Message<'static> {
    Message::plain("schedule.field.minute", "the minute field")
}

/// A cron expression says when something runs, in five fields apart by spaces. It opens the sentence that says what is wrong with the field.
pub(crate) const fn field_hour() -> Message<'static> {
    Message::plain("schedule.field.hour", "the hour field")
}

/// A cron expression says when something runs, in five fields apart by spaces. It opens the sentence that says what is wrong with the field. It is the day of the month.
pub(crate) const fn field_day() -> Message<'static> {
    Message::plain("schedule.field.day", "the day field")
}

/// A cron expression says when something runs, in five fields apart by spaces. It opens the sentence that says what is wrong with the field.
pub(crate) const fn field_month() -> Message<'static> {
    Message::plain("schedule.field.month", "the month field")
}

/// A cron expression says when something runs, in five fields apart by spaces. It opens the sentence that says what is wrong with the field. It is the day of the week.
pub(crate) const fn field_weekday() -> Message<'static> {
    Message::plain("schedule.field.weekday", "the weekday field")
}

/// A schedule says when something runs.
pub(crate) fn kind_too_long(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = format!("the text is longer than {limit} bytes");
    Message::new("schedule.kind.too_long", english)
        .public("limit", limit)
}

/// A cron expression says when something runs, in five fields apart by spaces.
pub(crate) fn kind_fields(found: impl Into<Whole>) -> Message<'static> {
    let found: Whole = found.into();
    let english = if found.get() == 1 {
        format!("the expression has {found} field where it needs five")
    } else {
        format!("the expression has {found} fields where it needs five")
    };
    Message::new("schedule.kind.fields", english)
        .public("found", found)
}

/// A cron expression says when something runs, in five fields apart by spaces. A shortcut is a word that stands for one, and what starts with `@` stays as it is.
pub(crate) const fn kind_shortcut() -> Message<'static> {
    Message::plain("schedule.kind.shortcut", "the shortcut is none of @hourly, @daily, @midnight, @weekly, @monthly, @yearly and @annually")
}

/// A cron expression says when something runs, in five fields apart by spaces. The field is one of the messages under `field`.
pub(crate) fn kind_name(field: &dyn Says) -> Message<'_> {
    let english = format!("{field} names a word where it needs a number");
    Message::new("schedule.kind.name", english)
        .public("field", field.said())
}

/// A cron expression says when something runs, in five fields apart by spaces. The field is one of the messages under `field`. The letters and signs stay as they are.
pub(crate) fn kind_special(field: &dyn Says) -> Message<'_> {
    let english = format!("{field} holds L, W, # or ?, which this cron does not read");
    Message::new("schedule.kind.special", english)
        .public("field", field.said())
}

/// A cron expression says when something runs, in five fields apart by spaces. The field is one of the messages under `field`.
pub(crate) fn kind_value(field: &dyn Says) -> Message<'_> {
    let english = format!("{field} holds a part that is no number, range or step");
    Message::new("schedule.kind.value", english)
        .public("field", field.said())
}

/// A cron expression says when something runs, in five fields apart by spaces. The field is one of the messages under `field`.
pub(crate) fn kind_out_of_bounds(field: &dyn Says, low: impl Into<Whole>, high: impl Into<Whole>) -> Message<'_> {
    let low: Whole = low.into();
    let high: Whole = high.into();
    let english = format!("{field} holds a number outside {low} to {high}");
    Message::new("schedule.kind.out_of_bounds", english)
        .public("field", field.said())
        .public("low", low)
        .public("high", high)
}

/// A cron expression says when something runs, in five fields apart by spaces. The field is one of the messages under `field`.
pub(crate) fn kind_backwards(field: &dyn Says) -> Message<'_> {
    let english = format!("{field} holds a range that starts after it ends");
    Message::new("schedule.kind.backwards", english)
        .public("field", field.said())
}

/// A cron expression says when something runs, in five fields apart by spaces. The field is one of the messages under `field`. A step says that only one in so many counts.
pub(crate) fn kind_step(field: &dyn Says, high: impl Into<Whole>) -> Message<'_> {
    let high: Whole = high.into();
    let english = format!("{field} holds a step that is not 1 to {high}, or one after a single number");
    Message::new("schedule.kind.step", english)
        .public("field", field.said())
        .public("high", high)
}

/// A cron expression says when something runs, in five fields apart by spaces.
pub(crate) const fn kind_never() -> Message<'static> {
    Message::plain("schedule.kind.never", "the expression names only days its months never have")
}

/// Quiet hours are a part of the day in which nothing is sent.
pub(crate) const fn kind_window() -> Message<'static> {
    Message::plain("schedule.kind.window", "the window is not two times of day joined by -")
}

/// Quiet hours are a part of the day in which nothing is sent.
pub(crate) const fn kind_time() -> Message<'static> {
    Message::plain("schedule.kind.time", "the window holds an hour past 23 or a minute past 59")
}

/// Quiet hours are a part of the day in which nothing is sent.
pub(crate) const fn kind_no_width() -> Message<'static> {
    Message::plain("schedule.kind.no_width", "the window starts and ends at the same minute")
}

/// Quiet hours are a part of the day in which nothing is sent. They may be kept on some days of the week alone.
pub(crate) const fn kind_days() -> Message<'static> {
    Message::plain("schedule.kind.days", "the days are not names of days joined by , and -")
}

/// Quiet hours are a part of the day in which nothing is sent. They may be kept on some days of the week alone.
pub(crate) const fn kind_always() -> Message<'static> {
    Message::plain("schedule.kind.always", "the window holds every minute of the week")
}

/// An interval says how often something runs.
pub(crate) fn kind_interval(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the interval is not 1 to {most} minutes");
    Message::new("schedule.kind.interval", english)
        .public("most", most)
}

/// A schedule says when something runs.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unscheduled() -> Sentence<'static> {
    Sentence::plain("schedule.explained.unscheduled", "Nothing runs at the times it was meant to name.")
}

/// Quiet hours are a part of the day in which nothing is sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unquieted() -> Sentence<'static> {
    Sentence::plain("schedule.explained.unquieted", "Nothing is held back for quiet hours.")
}

/// Quiet hours are a part of the day in which nothing is sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_window_what() -> Sentence<'static> {
    Sentence::plain("schedule.explained.window.what", "The quiet hours cannot be read.")
}

/// Quiet hours are a part of the day in which nothing is sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_window_todo() -> Sentence<'static> {
    Sentence::plain("schedule.explained.window.todo", "Write the window as two times of day joined by -, such as 22:00-07:00.")
}

/// Quiet hours are a part of the day in which nothing is sent. They may be kept on some days of the week alone.
#[cfg(feature = "problem")]
pub(crate) const fn explained_days_what() -> Sentence<'static> {
    Sentence::plain("schedule.explained.days.what", "The days of the quiet hours cannot be read.")
}

/// Quiet hours are a part of the day in which nothing is sent. They may be kept on some days of the week alone. The days are written so in every language.
#[cfg(feature = "problem")]
pub(crate) const fn explained_days_todo() -> Sentence<'static> {
    Sentence::plain("schedule.explained.days.todo", "Name the days Mon to Sun, alone or as ranges joined by , such as Mon-Fri or Sat,Sun, before the window.")
}

/// Quiet hours are a part of the day in which nothing is sent. They may be kept on some days of the week alone.
#[cfg(feature = "problem")]
pub(crate) const fn explained_always_what() -> Sentence<'static> {
    Sentence::plain("schedule.explained.always.what", "The quiet hours never end.")
}

/// Quiet hours are a part of the day in which nothing is sent. They may be kept on some days of the week alone.
#[cfg(feature = "problem")]
pub(crate) const fn explained_always_todo() -> Sentence<'static> {
    Sentence::plain("schedule.explained.always.todo", "Leave some of the week outside them, or hold everything back without a window.")
}

/// An interval says how often something runs. A job is what runs.
#[cfg(feature = "problem")]
pub(crate) const fn explained_interval_what() -> Sentence<'static> {
    Sentence::plain("schedule.explained.interval.what", "The interval is none a job runs by.")
}

/// An interval says how often something runs. A cron expression says when something runs, in five fields apart by spaces.
#[cfg(feature = "problem")]
pub(crate) const fn explained_interval_todo() -> Sentence<'static> {
    Sentence::plain("schedule.explained.interval.todo", "Name a whole number of minutes from 1 to 525600, or a cron expression for a time of day.")
}

/// A schedule says when something runs.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_long_what() -> Sentence<'static> {
    Sentence::plain("schedule.explained.too_long.what", "The schedule is longer than any schedule needs.")
}

/// A cron expression says when something runs, in five fields apart by spaces. What starts with `@` stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_long_todo() -> Sentence<'static> {
    Sentence::plain("schedule.explained.too_long.todo", "Write five fields, or one of @hourly, @daily, @midnight, @weekly, @monthly, @yearly and @annually.")
}

/// A schedule says when something runs.
#[cfg(feature = "problem")]
pub(crate) const fn explained_never_what() -> Sentence<'static> {
    Sentence::plain("schedule.explained.never.what", "The schedule never fires.")
}

/// A schedule says when something runs.
#[cfg(feature = "problem")]
pub(crate) const fn explained_never_todo() -> Sentence<'static> {
    Sentence::plain("schedule.explained.never.todo", "Name a day that its months have.")
}

/// A schedule says when something runs.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_what() -> Sentence<'static> {
    Sentence::plain("schedule.explained.unread.what", "The schedule cannot be read.")
}

/// A cron expression says when something runs, in five fields apart by spaces. What starts with `@` stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_todo() -> Sentence<'static> {
    Sentence::plain("schedule.explained.unread.todo", "Write five fields of numbers, *, ranges, steps and lists, or one of @hourly, @daily, @midnight, @weekly, @monthly, @yearly and @annually.")
}
