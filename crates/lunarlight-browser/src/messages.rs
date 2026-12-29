//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. A frame is a message the browser sent, written as JSON.
pub(crate) const fn reason_unreadable() -> Message<'static> {
    Message::plain("browser.reason.unreadable", "the frame is not JSON")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. A frame is a message the browser sent, written as JSON.
pub(crate) const fn reason_too_large() -> Message<'static> {
    Message::plain("browser.reason.too_large", "the frame is longer than the run reads")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. A frame is a message the browser sent, written as JSON.
pub(crate) const fn reason_too_deep() -> Message<'static> {
    Message::plain("browser.reason.too_deep", "the frame nests deeper than the run reads")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. A frame is a message the browser sent, written as JSON.
pub(crate) const fn reason_repeated() -> Message<'static> {
    Message::plain("browser.reason.repeated", "the frame names a member twice")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. A frame is a message the browser sent, written as JSON.
pub(crate) const fn reason_malformed() -> Message<'static> {
    Message::plain("browser.reason.malformed", "the frame is not written as the protocol writes one")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages.
pub(crate) const fn reason_no_pages() -> Message<'static> {
    Message::plain("browser.reason.no_pages", "the plan names no page")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages.
pub(crate) const fn reason_too_many_pages() -> Message<'static> {
    Message::plain("browser.reason.too_many_pages", "the plan names more pages than a run takes")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages.
pub(crate) const fn reason_bad_url() -> Message<'static> {
    Message::plain("browser.reason.bad_url", "the page's address is no http or https URL a run takes")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Elements of a page are marked by an attribute, each with a name. The marker is that attribute.
pub(crate) const fn reason_bad_marker() -> Message<'static> {
    Message::plain("browser.reason.bad_marker", "the marker is no attribute name a run takes")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. The viewport is the part of a page that is seen at once.
pub(crate) const fn reason_bad_viewport() -> Message<'static> {
    Message::plain("browser.reason.bad_viewport", "the viewport has a side a run does not take")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. The device scale is how many dots of a screen are drawn for one of the page.
pub(crate) const fn reason_bad_scale() -> Message<'static> {
    Message::plain("browser.reason.bad_scale", "the device scale is outside what a run takes")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. To shoot a page is to take its picture.
pub(crate) const fn reason_timed_out() -> Message<'static> {
    Message::plain("browser.reason.timed_out", "the page was not shot within its time")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages.
pub(crate) const fn reason_navigation() -> Message<'static> {
    Message::plain("browser.reason.navigation", "the browser could not go to the page")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages.
pub(crate) const fn reason_crashed() -> Message<'static> {
    Message::plain("browser.reason.crashed", "the page's tab crashed or was closed")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages.
pub(crate) const fn reason_refused() -> Message<'static> {
    Message::plain("browser.reason.refused", "the browser answered a command with an error")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. The measuring script is code the run has the page run, to learn where its elements are.
pub(crate) const fn reason_bad_measure() -> Message<'static> {
    Message::plain("browser.reason.bad_measure", "the page did not answer the measuring script as it writes")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Elements of a page are marked by an attribute, each with a name.
pub(crate) const fn reason_bad_name() -> Message<'static> {
    Message::plain("browser.reason.bad_name", "a marked element's name is not one a run takes")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Elements of a page are marked by an attribute, each with a name.
pub(crate) const fn reason_duplicate_name() -> Message<'static> {
    Message::plain("browser.reason.duplicate_name", "two marked elements have the same name")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Elements of a page are marked by an attribute, each with a name. To shoot an element is to take its picture.
pub(crate) const fn reason_too_many() -> Message<'static> {
    Message::plain("browser.reason.too_many", "the page marks more elements or texts than a run shoots")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. The rectangle is where an element of the page is.
pub(crate) const fn reason_bad_rect() -> Message<'static> {
    Message::plain("browser.reason.bad_rect", "a rectangle is further out than any page reaches")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. PNG is a format of pictures, and base64 a way to write one as text.
pub(crate) const fn reason_bad_image() -> Message<'static> {
    Message::plain("browser.reason.bad_image", "the browser's capture is not a PNG in base64")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages.
pub(crate) const fn reason_closed() -> Message<'static> {
    Message::plain("browser.reason.closed", "the connection to the browser ended")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Before the pages it may take steps, such as signing in. A selector is the text that says which element of the page one is done to.
pub(crate) const fn reason_bad_selector() -> Message<'static> {
    Message::plain("browser.reason.bad_selector", "a step's selector is not one a run takes")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Before the pages it may take steps, such as signing in.
pub(crate) const fn reason_bad_steps() -> Message<'static> {
    Message::plain("browser.reason.bad_steps", "the steps do not begin by going somewhere and end by waiting")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Before the pages it may take steps, such as signing in. The value is one such as a password, bound to the hosts it may be sent to.
pub(crate) const fn reason_misdirected() -> Message<'static> {
    Message::plain("browser.reason.misdirected", "a step fills in a value on a host it is not bound to")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. The margin is what is kept around a text in its picture.
pub(crate) const fn reason_bad_margin() -> Message<'static> {
    Message::plain("browser.reason.bad_margin", "the margin around a text is wider than a run takes")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Before the pages it may take steps, such as signing in. The origin is the scheme, the host and the port of an address.
pub(crate) const fn reason_elsewhere() -> Message<'static> {
    Message::plain("browser.reason.elsewhere", "the page is not of the origin a value was to be filled in at")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Before the pages it may take steps, such as signing in.
pub(crate) const fn reason_unfit() -> Message<'static> {
    Message::plain("browser.reason.unfit", "the page has nothing the step can be done to")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Before the pages it may take steps, such as signing in.
pub(crate) const fn reason_not_prepared() -> Message<'static> {
    Message::plain("browser.reason.not_prepared", "a step before the pages was not carried out")
}

/// The reason is one of the messages under `reason`. The byte is that of the text where it is wrong, counted from 0.
pub(crate) fn at_byte(reason: &dyn Says, at: impl Into<Whole>) -> Message<'_> {
    let at: Whole = at.into();
    let english = format!("{reason}, at byte {at}");
    Message::new("browser.at.byte", english)
        .public("reason", reason.said())
        .public("at", at)
}

/// The reason is `reason.bad_url`. The page is the number of one in the plan, counted from 0.
pub(crate) fn at_page(reason: &dyn Says, at: impl Into<Whole>) -> Message<'_> {
    let at: Whole = at.into();
    let english = format!("{reason}, at page {at}");
    Message::new("browser.at.page", english)
        .public("reason", reason.said())
        .public("at", at)
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. A frame is a message the browser sent, written as JSON.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread() -> Sentence<'static> {
    Sentence::plain("browser.explained.unread", "Nothing of the frame was acted on.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unplanned() -> Sentence<'static> {
    Sentence::plain("browser.explained.unplanned", "No plan was made, so no browser was told anything.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. A shot is a picture of a page or of a part of it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unshot() -> Sentence<'static> {
    Sentence::plain("browser.explained.unshot", "The page has no shots, and the run went on to the next page.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Before the pages it may take steps, such as signing in. To shoot a page is to take its picture.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unprepared() -> Sentence<'static> {
    Sentence::plain("browser.explained.unprepared", "The run ended there, and no page was shot.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. A frame is a message the browser sent, written as JSON.
#[cfg(feature = "problem")]
pub(crate) const fn explained_frame_what() -> Sentence<'static> {
    Sentence::plain("browser.explained.frame.what", "A frame the browser sent could not be read.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. The endpoint is the address the browser is driven at.
#[cfg(feature = "problem")]
pub(crate) const fn explained_frame_todo() -> Sentence<'static> {
    Sentence::plain("browser.explained.frame.todo", "Check that the endpoint is a browser's, and that the protocol is the one it speaks.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. A frame is a message the browser sent, written as JSON.
#[cfg(feature = "problem")]
pub(crate) const fn explained_larger_what() -> Sentence<'static> {
    Sentence::plain("browser.explained.larger.what", "A frame the browser sent is larger than the run reads.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. A capture is a page's picture.
#[cfg(feature = "problem")]
pub(crate) const fn explained_larger_todo() -> Sentence<'static> {
    Sentence::plain("browser.explained.larger.todo", "Raise the plan's limits where a page's capture is this large.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages.
#[cfg(feature = "problem")]
pub(crate) const fn explained_pages_what() -> Sentence<'static> {
    Sentence::plain("browser.explained.pages.what", "The plan names no page, or more than a run takes.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages.
#[cfg(feature = "problem")]
pub(crate) const fn explained_pages_todo() -> Sentence<'static> {
    Sentence::plain("browser.explained.pages.todo", "Name at least one page, and split a longer list over several runs.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages.
#[cfg(feature = "problem")]
pub(crate) const fn explained_url_what() -> Sentence<'static> {
    Sentence::plain("browser.explained.url.what", "A page's address is not one a run takes.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. A login is a name with or without a password, written in the address.
#[cfg(feature = "problem")]
pub(crate) const fn explained_url_todo() -> Sentence<'static> {
    Sentence::plain("browser.explained.url.todo", "Give an http or https URL with a host and no login.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Elements of a page are marked by an attribute, each with a name. The marker is that attribute.
#[cfg(feature = "problem")]
pub(crate) const fn explained_marker_what() -> Sentence<'static> {
    Sentence::plain("browser.explained.marker.what", "The marker is not an attribute name a run takes.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Elements of a page are marked by an attribute, each with a name. data-shot is one, and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_marker_todo() -> Sentence<'static> {
    Sentence::plain("browser.explained.marker.todo", "Name an attribute of lower-case letters, digits and hyphens, such as data-shot.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. The viewport is the part of a page that is seen at once, and the device scale how many dots of a screen are drawn for one of the page.
#[cfg(feature = "problem")]
pub(crate) const fn explained_size_what() -> Sentence<'static> {
    Sentence::plain("browser.explained.size.what", "The viewport or the device scale is outside what a run takes.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. The viewport is the part of a page that is seen at once, and the device scale how many dots of a screen are drawn for one of the page.
#[cfg(feature = "problem")]
pub(crate) const fn explained_size_todo() -> Sentence<'static> {
    Sentence::plain("browser.explained.size.todo", "Give a viewport and a device scale a browser can lay a page out at.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. To shoot a page is to take its picture.
#[cfg(feature = "problem")]
pub(crate) const fn explained_timed_out_what() -> Sentence<'static> {
    Sentence::plain("browser.explained.timed_out.what", "A page was not shot within its time.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages.
#[cfg(feature = "problem")]
pub(crate) const fn explained_timed_out_todo() -> Sentence<'static> {
    Sentence::plain("browser.explained.timed_out.todo", "Check that the page loads, or give the plan a longer time for each page.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages.
#[cfg(feature = "problem")]
pub(crate) const fn explained_navigation_what() -> Sentence<'static> {
    Sentence::plain("browser.explained.navigation.what", "The browser could not go to a page.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages.
#[cfg(feature = "problem")]
pub(crate) const fn explained_navigation_todo() -> Sentence<'static> {
    Sentence::plain("browser.explained.navigation.todo", "Check that the address is reachable from where the browser runs.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages.
#[cfg(feature = "problem")]
pub(crate) const fn explained_lost_what() -> Sentence<'static> {
    Sentence::plain("browser.explained.lost.what", "The page's tab or the connection to the browser was lost.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages.
#[cfg(feature = "problem")]
pub(crate) const fn explained_lost_todo() -> Sentence<'static> {
    Sentence::plain("browser.explained.lost.todo", "Check that the browser is still running, and run the page again.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_what() -> Sentence<'static> {
    Sentence::plain("browser.explained.refused.what", "The browser answered a command with an error.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo() -> Sentence<'static> {
    Sentence::plain("browser.explained.refused.todo", "Check that the browser is one whose version speaks the protocol's commands.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages.
#[cfg(feature = "problem")]
pub(crate) const fn explained_answer_what() -> Sentence<'static> {
    Sentence::plain("browser.explained.answer.what", "What the page or the browser answered is not what a run reads.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. The endpoint is the address the browser is driven at.
#[cfg(feature = "problem")]
pub(crate) const fn explained_answer_todo() -> Sentence<'static> {
    Sentence::plain("browser.explained.answer.todo", "Check that the endpoint is a browser's and the page is one it can lay out.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Elements of a page are marked by an attribute, each with a name.
#[cfg(feature = "problem")]
pub(crate) const fn explained_name_what() -> Sentence<'static> {
    Sentence::plain("browser.explained.name.what", "A marked element's name cannot be taken.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Elements of a page are marked by an attribute, each with a name.
#[cfg(feature = "problem")]
pub(crate) const fn explained_name_todo() -> Sentence<'static> {
    Sentence::plain("browser.explained.name.todo", "Name each marked element once, in letters, digits, dots, underscores and hyphens.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Elements of a page are marked by an attribute, each with a name. To shoot an element is to take its picture.
#[cfg(feature = "problem")]
pub(crate) const fn explained_many_what() -> Sentence<'static> {
    Sentence::plain("browser.explained.many.what", "The page marks more elements or texts than a run shoots.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Elements of a page are marked by an attribute, each with a name. The bound is the plan's own limit.
#[cfg(feature = "problem")]
pub(crate) const fn explained_many_todo() -> Sentence<'static> {
    Sentence::plain("browser.explained.many.todo", "Mark fewer of them, or raise the plan's bound on them.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Before the pages it may take steps, such as signing in. The margin is what is kept around a text in its picture.
#[cfg(feature = "problem")]
pub(crate) const fn explained_steps_what() -> Sentence<'static> {
    Sentence::plain("browser.explained.steps.what", "The steps or the margin of the plan are not ones a run takes.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Before the pages it may take steps, such as signing in.
#[cfg(feature = "problem")]
pub(crate) const fn explained_steps_todo() -> Sentence<'static> {
    Sentence::plain("browser.explained.steps.todo", "Begin the steps by going somewhere, end them by waiting, and name each element.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Before the pages it may take steps, such as signing in. The value is one such as a password, bound to the hosts it may be sent to.
#[cfg(feature = "problem")]
pub(crate) const fn explained_misdirected_what() -> Sentence<'static> {
    Sentence::plain("browser.explained.misdirected.what", "A step fills in a value on a host it is not bound to.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Before the pages it may take steps, such as signing in. The value is one such as a password, bound to the hosts it may be sent to.
#[cfg(feature = "problem")]
pub(crate) const fn explained_misdirected_todo() -> Sentence<'static> {
    Sentence::plain("browser.explained.misdirected.todo", "Go to a host the value may be sent to, or wait there, before the step that fills it.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Before the pages it may take steps, such as signing in.
#[cfg(feature = "problem")]
pub(crate) const fn explained_elsewhere_what() -> Sentence<'static> {
    Sentence::plain("browser.explained.elsewhere.what", "The page led elsewhere before a value was filled in.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Before the pages it may take steps, such as signing in.
#[cfg(feature = "problem")]
pub(crate) const fn explained_elsewhere_todo() -> Sentence<'static> {
    Sentence::plain("browser.explained.elsewhere.todo", "Wait for the address the page leads to in a step of its own, if the value is for it.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Before the pages it may take steps, such as signing in.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unfit_what() -> Sentence<'static> {
    Sentence::plain("browser.explained.unfit.what", "What is done before the pages was not done.")
}

/// A run takes pictures of web pages with a browser it drives, by a plan that names the pages. Before the pages it may take steps, such as signing in. A selector is the text that says which element of the page one is done to.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unfit_todo() -> Sentence<'static> {
    Sentence::plain("browser.explained.unfit.todo", "Check the step's selector against the page the step before leads to.")
}
