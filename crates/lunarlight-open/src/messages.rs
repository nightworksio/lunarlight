//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::Message;
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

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

/// The page is one of a program on this machine, shown in a browser. Its address is that of the page.
#[cfg(feature = "problem")]
pub(crate) const fn explained_page_what() -> Sentence<'static> {
    Sentence::plain("open.explained.page.what", "The address is no page of this machine's own.")
}

/// The page is one of a program on this machine, shown in a browser.
#[cfg(feature = "problem")]
pub(crate) const fn explained_page_means() -> Sentence<'static> {
    Sentence::plain("open.explained.page.means", "No browser was asked to open it.")
}

/// The page is one of a program on this machine, shown in a browser. The address is an example, and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_page_unreadable() -> Sentence<'static> {
    Sentence::plain("open.explained.page.unreadable", "Write it as a URL, such as http://127.0.0.1:8080/.")
}

/// The page is one of a program on this machine, shown in a browser. http and https are what an address begins with, and stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_page_scheme() -> Sentence<'static> {
    Sentence::plain("open.explained.page.scheme", "Serve the page over http or https.")
}

/// The page is one of a program on this machine, shown in a browser. A login is a name with or without a password, written in the address.
#[cfg(feature = "problem")]
pub(crate) const fn explained_page_login() -> Sentence<'static> {
    Sentence::plain("open.explained.page.login", "Leave the login out of the address.")
}

/// The page is one of a program on this machine, shown in a browser. localhost is this machine's own name, and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_page_elsewhere() -> Sentence<'static> {
    Sentence::plain("open.explained.page.elsewhere", "Name a page at localhost or at a loopback address.")
}

/// It is said to whoever runs a command that shows a page in a browser.
#[cfg(feature = "problem")]
pub(crate) const fn explained_browser_what() -> Sentence<'static> {
    Sentence::plain("open.explained.browser.what", "No browser was opened.")
}

/// It is said to whoever runs a command that shows a page in a browser.
#[cfg(feature = "problem")]
pub(crate) const fn explained_browser_means() -> Sentence<'static> {
    Sentence::plain("open.explained.browser.means", "The page is not shown, and is at its address still.")
}

/// It is said to whoever runs a command that shows a page in a browser. The port is the number in the page's address.
#[cfg(feature = "problem")]
pub(crate) const fn explained_browser_remote() -> Sentence<'static> {
    Sentence::plain("open.explained.browser.remote", "Forward the page's port to the machine you sit at, and open the address there.")
}

/// It is said to whoever runs a command that shows a page in a browser.
#[cfg(feature = "problem")]
pub(crate) const fn explained_browser_no_display() -> Sentence<'static> {
    Sentence::plain("open.explained.browser.no_display", "Open the address in a browser that can reach this machine.")
}

/// It is said to whoever runs a command that shows a page in a browser.
#[cfg(feature = "problem")]
pub(crate) const fn explained_browser_no_opener() -> Sentence<'static> {
    Sentence::plain("open.explained.browser.no_opener", "Open the address in a browser yourself, or install one that opens pages for other programs.")
}

/// It is said to whoever runs a command that shows a page in a browser.
#[cfg(feature = "problem")]
pub(crate) const fn explained_browser_failed() -> Sentence<'static> {
    Sentence::plain("open.explained.browser.failed", "Open the address in a browser yourself.")
}
