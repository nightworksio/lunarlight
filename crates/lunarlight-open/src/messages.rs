//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::Message;

/// The page is one of a program on this machine, shown in a browser, and its address is that of the page.
pub(crate) const fn page_unreadable() -> Message<'static> {
    Message::plain("open.page.unreadable", "the page's address is no URL")
}

/// The page is one of a program on this machine, shown in a browser, and its address is that of the page. http and https are what an address begins with, and stay as they are.
pub(crate) const fn page_scheme() -> Message<'static> {
    Message::plain("open.page.scheme", "the page's address is neither http nor https")
}

/// The page is one of a program on this machine, shown in a browser, and its address is that of the page. A login is a name with or without a password, written in the address.
pub(crate) const fn page_login() -> Message<'static> {
    Message::plain("open.page.login", "the page's address carries a login")
}

/// The page is one of a program on this machine, shown in a browser, and its address is that of the page.
pub(crate) const fn page_elsewhere() -> Message<'static> {
    Message::plain("open.page.elsewhere", "the page is at another machine than this one")
}

/// It is said to whoever runs a command. SSH is how a command is run on another machine.
pub(crate) const fn browser_remote() -> Message<'static> {
    Message::plain("open.browser.remote", "No browser was opened, as this runs over SSH")
}

/// It is said to whoever runs a command, on a server for example.
pub(crate) const fn browser_no_display() -> Message<'static> {
    Message::plain("open.browser.no_display", "No browser was opened, as this machine has no display")
}

/// It is said to whoever runs a command.
pub(crate) const fn browser_no_opener() -> Message<'static> {
    Message::plain("open.browser.no_opener", "No browser was opened, as this machine has none that is known")
}

/// It is said to whoever runs a command. The one that was asked is a browser.
pub(crate) const fn browser_failed() -> Message<'static> {
    Message::plain("open.browser.failed", "No browser was opened, as the one that was asked did not")
}
