//! The buttons a message carries: a link a member opens, or an action
//! whose press the chat sends back in, each written as its vendor shows one.
//!
//! A button's label is plain text on every vendor that shows one, so
//! nothing in it is read as markup, a mention or a link. A press of an
//! action comes back in as a [`Press`](crate::Press) naming the button's
//! id, and its value where the vendor carries one.

use lunarlight_json::{Limits, New, Options, parse_object};

use crate::error::{Error, Kind};
use crate::post::web;
use crate::target::{Target, Way};
use crate::thread::past;
use crate::vendor::Vendor;

mod confirm;

pub use confirm::{
    Confirm, MOST_CONFIRM_LABEL_CHARS, MOST_CONFIRM_TEXT_CHARS, MOST_CONFIRM_TITLE_CHARS,
};

/// The most buttons one message carries: Discord shows five rows of five
/// (<https://discord.com/developers/docs/components/reference#action-row>),
/// and Slack's `actions` block holds 25 elements
/// (<https://docs.slack.dev/reference/block-kit/blocks/actions-block/>).
pub const MOST_BUTTONS: usize = 25;
/// The most characters of a button's label: Slack's button text, the
/// shortest of the vendors' (<https://docs.slack.dev/reference/block-kit/block-elements/button-element/>);
/// Discord's holds 80.
pub const MOST_BUTTON_LABEL_CHARS: usize = 75;
/// The most characters of an action's id: Slack's `action_id`, the
/// longest a vendor that bounds one takes
/// (<https://docs.slack.dev/reference/block-kit/block-elements/button-element/>).
/// Microsoft names no bound for the `verb` of a card's `Action.Execute`,
/// nor Matrix for the member an answer names its action by, so an id is
/// held to this one there: a press sends the id back whole, and an id is
/// a name, not a text.
pub const MOST_BUTTON_ID_CHARS: usize = 255;
/// The most characters of an action's id on Discord, its `custom_id`
/// (<https://discord.com/developers/docs/components/reference#button>).
pub const MOST_DISCORD_BUTTON_ID_CHARS: usize = 100;
/// The most characters of the URL a link button opens on Discord
/// (<https://discord.com/developers/docs/components/reference#button>).
pub const MOST_DISCORD_BUTTON_URL_CHARS: usize = 512;
/// The most characters of the URL a link button opens on Slack
/// (<https://docs.slack.dev/reference/block-kit/block-elements/button-element/>).
pub const MOST_SLACK_BUTTON_URL_CHARS: usize = 3_000;
/// The most characters of the value an action carries: Slack's button
/// `value` (<https://docs.slack.dev/reference/block-kit/block-elements/button-element/>).
pub const MOST_BUTTON_VALUE_CHARS: usize = 2_000;

/// The Adaptive Card version a Teams card holding an `Action.Execute`
/// names: Teams takes the action from cards of 1.5
/// (<https://learn.microsoft.com/en-us/microsoftteams/platform/task-modules-and-cards/cards/universal-actions-for-adaptive-cards/work-with-universal-actions-for-adaptive-cards>).
pub(crate) const EXECUTING_VERSION: &str = "1.5";
/// How many buttons one Discord row holds (same page as [`MOST_BUTTONS`]).
const ROW: usize = 5;
/// How deep a value's JSON is read.
const MOST_VALUE_DEPTH: usize = 16;

/// How an action's button is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Style {
    /// The one a member is asked to press: Discord's and Slack's primary,
    /// Teams' positive.
    Primary,
    /// A plain button, as each vendor draws one where it is given no
    /// style.
    #[default]
    Secondary,
    /// One that destroys or undoes: Discord's and Slack's danger, Teams'
    /// destructive.
    Danger,
}

impl Style {
    /// Every style.
    pub const ALL: [Self; 3] = [Self::Primary, Self::Secondary, Self::Danger];

    /// The style's name, in `snake_case`, as a vector writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::Secondary => "secondary",
            Self::Danger => "danger",
        }
    }

    /// Discord's number for it
    /// (<https://discord.com/developers/docs/components/reference#button-button-styles>).
    const fn discord(self) -> u8 {
        match self {
            Self::Primary => 1,
            Self::Secondary => 2,
            Self::Danger => 4,
        }
    }

    /// Slack's name for it, where it is not the plain one.
    const fn slack(self) -> Option<&'static str> {
        match self {
            Self::Primary => Some("primary"),
            Self::Secondary => None,
            Self::Danger => Some("danger"),
        }
    }

    /// Teams' name for it, where it is not the plain one
    /// (<https://adaptivecards.microsoft.com/?topic=Action.Execute>, `style`).
    const fn teams(self) -> Option<&'static str> {
        match self {
            Self::Primary => Some("positive"),
            Self::Secondary => None,
            Self::Danger => Some("destructive"),
        }
    }
}

/// What a button does when it is pressed.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Does {
    /// Opens the web address.
    Link(String),
    /// Sends the press back in, naming the id, with the value where it
    /// carries one, once the member confirmed it where it asks.
    Action {
        id: String,
        style: Style,
        value: Option<Carried>,
        confirm: Option<Confirm>,
    },
}

/// The value an action's press carries.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Carried {
    /// A JSON object, as it was written.
    Object(String),
    /// Any text.
    Plain(String),
}

impl Carried {
    /// The value, as a press names it.
    fn text(&self) -> &str {
        match self {
            Self::Object(text) | Self::Plain(text) => text,
        }
    }
}

/// A button a message carries: a link a member opens, or an action whose
/// press the chat sends back in.
///
/// ```
/// use lunarlight_chat::{Button, Post, Style};
///
/// let post = Post::new("Release 2.0", "It is out.")?
///     .button(Button::link("Notes", "https://example.org/2.0")?)
///     .button(Button::action("Subscribe", "subscribe", Style::Primary)?);
/// assert_eq!(post.buttons().len(), 2);
/// # Ok::<(), lunarlight_chat::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Button {
    label: String,
    does: Does,
}

impl Button {
    /// The button labelled `label` that opens `url`.
    ///
    /// The label is folded onto one line: every run of white space is one
    /// space, and none is kept at either end.
    ///
    /// # Errors
    ///
    /// [`Kind::BadButton`] where the label is empty or longer than
    /// [`MOST_BUTTON_LABEL_CHARS`], with the [`sizes`](Error::sizes) where
    /// it is longer, or `url` is not a web address as a post's
    /// [`link`](crate::Post::link) is. How long an address may be is each
    /// vendor's own to say, [`Vendor::most_button_url`], so a button is
    /// held to it by the target it is posted to, and a link that one chat
    /// takes is not refused for another's bound.
    pub fn link(label: &str, url: &str) -> Result<Self, Error> {
        if !web(url) {
            return Err(Error::new(Kind::BadButton));
        }
        Ok(Self {
            label: labelled(label, MOST_BUTTON_LABEL_CHARS)?,
            does: Does::Link(url.to_owned()),
        })
    }

    /// The button labelled `label`, drawn as `style`, whose press the chat
    /// sends back in naming `id`.
    ///
    /// # Errors
    ///
    /// [`Kind::BadButton`] where the label is as [`link`](Self::link)
    /// refuses one, or `id` is not 1 to [`MOST_BUTTON_ID_CHARS`]
    /// characters, none of them a control character or white space: an id
    /// is one word in any script, which each vendor's JSON carries as it
    /// is written and a press names as it was given. How long it may be
    /// on one vendor is that vendor's to say,
    /// [`Vendor::most_button_id`], and the target it is posted to holds
    /// it to that.
    pub fn action(label: &str, id: &str, style: Style) -> Result<Self, Error> {
        if !word(id, MOST_BUTTON_ID_CHARS) {
            return Err(Error::new(Kind::BadButton));
        }
        Ok(Self {
            label: labelled(label, MOST_BUTTON_LABEL_CHARS)?,
            does: Does::Action {
                id: id.to_owned(),
                style,
                value: None,
                confirm: None,
            },
        })
    }

    /// The action `id` with no label, for a room that shows none: a Matrix
    /// answer carries an action's id alone, which a reply to it presses, and
    /// has no place a reader would see a label in. Every vendor that shows
    /// buttons refuses it, as a button of no words tells nobody what it does.
    ///
    /// # Errors
    ///
    /// [`Kind::BadButton`] where `id` is as [`action`](Self::action)
    /// refuses one.
    pub fn unlabelled(id: &str) -> Result<Self, Error> {
        if !word(id, MOST_BUTTON_ID_CHARS) {
            return Err(Error::new(Kind::BadButton));
        }
        Ok(Self {
            label: String::new(),
            does: Does::Action {
                id: id.to_owned(),
                style: Style::Secondary,
                value: None,
                confirm: None,
            },
        })
    }

    /// The same action, its press carrying `value`, a JSON object: Slack's
    /// button `value`, which a press names as it was given, and the `data`
    /// of Teams' `Action.Execute`, which a press names as its JSON. Discord
    /// carries no value beside an id, so a post to Discord refuses an
    /// action that carries one.
    ///
    /// # Errors
    ///
    /// [`Kind::BadButton`] where the button is a link, or `value` is not a
    /// JSON object of at most [`MOST_BUTTON_VALUE_CHARS`] characters.
    pub fn value(self, value: &str) -> Result<Self, Error> {
        let limits = Limits::default().bytes(value.len()).depth(MOST_VALUE_DEPTH);
        let object = value.chars().count() <= MOST_BUTTON_VALUE_CHARS
            && parse_object(value.as_bytes(), &Options::new().limits(limits)).is_ok();
        if !object {
            return Err(Error::new(Kind::BadButton));
        }
        self.carrying(Carried::Object(value.to_owned()))
    }

    /// The same action, its press carrying `value`, any text, such as the
    /// one name the action is about: Slack's button `value`
    /// (<https://docs.slack.dev/reference/block-kit/block-elements/button-element/>),
    /// which a press names as it was given. The `data` of Teams'
    /// `Action.Execute` is an object, so a post to Teams refuses an action
    /// that carries a plain value, as one to Discord refuses any.
    ///
    /// # Errors
    ///
    /// [`Kind::BadButton`] where the button is a link, or `value` is not 1
    /// to [`MOST_BUTTON_VALUE_CHARS`] characters.
    pub fn plain_value(self, value: &str) -> Result<Self, Error> {
        if !(1..=MOST_BUTTON_VALUE_CHARS).contains(&value.chars().count()) {
            return Err(Error::new(Kind::BadButton));
        }
        self.carrying(Carried::Plain(value.to_owned()))
    }

    /// The same action, its press carrying `carried`.
    fn carrying(self, carried: Carried) -> Result<Self, Error> {
        match self.does {
            Does::Action {
                id, style, confirm, ..
            } => Ok(Self {
                does: Does::Action {
                    id,
                    style,
                    value: Some(carried),
                    confirm,
                },
                ..self
            }),
            Does::Link(_) => Err(Error::new(Kind::BadButton)),
        }
    }

    /// The same action, a member asked in the dialog `confirm` before its
    /// press is sent in, on Slack. No other vendor asks, so a post to one
    /// refuses an action that does, rather than posting a button that acts
    /// at once.
    ///
    /// # Errors
    ///
    /// [`Kind::BadButton`] where the button is a link.
    pub fn confirm(self, confirm: Confirm) -> Result<Self, Error> {
        match self.does {
            Does::Action {
                id, style, value, ..
            } => Ok(Self {
                does: Does::Action {
                    id,
                    style,
                    value,
                    confirm: Some(confirm),
                },
                ..self
            }),
            Does::Link(_) => Err(Error::new(Kind::BadButton)),
        }
    }

    /// Its label, on one line, empty for an action made
    /// [`unlabelled`](Self::unlabelled).
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// The web address it opens, where it is a link.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        match &self.does {
            Does::Link(url) => Some(url),
            Does::Action { .. } => None,
        }
    }

    /// The id its press names, where it is an action.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        match &self.does {
            Does::Action { id, .. } => Some(id),
            Does::Link(_) => None,
        }
    }

    /// How it is drawn, where it is an action.
    #[must_use]
    pub const fn style(&self) -> Option<Style> {
        match &self.does {
            Does::Action { style, .. } => Some(*style),
            Does::Link(_) => None,
        }
    }

    /// The value its press carries, where it is an action given one.
    #[must_use]
    pub fn carries(&self) -> Option<&str> {
        match &self.does {
            Does::Action { value, .. } => value.as_ref().map(Carried::text),
            Does::Link(_) => None,
        }
    }

    /// The dialog a member confirms its press in, where it is an action
    /// given one.
    #[must_use]
    pub const fn confirms(&self) -> Option<&Confirm> {
        match &self.does {
            Does::Action { confirm, .. } => confirm.as_ref(),
            Does::Link(_) => None,
        }
    }
}

/// `label` folded onto one line, every run of white space one space and
/// none at either end, of 1 to `most` characters.
///
/// # Errors
///
/// As [`held`]'s.
fn labelled(label: &str, most: usize) -> Result<String, Error> {
    let words: Vec<&str> = label.split_whitespace().collect();
    held(words.join(" "), most)
}

/// `text`, where it is of 1 to `most` characters.
///
/// # Errors
///
/// [`Kind::BadButton`] where it is not, with the sizes where it is longer.
fn held(text: String, most: usize) -> Result<String, Error> {
    match text.chars().count() {
        0 => Err(Error::new(Kind::BadButton)),
        count if count > most => Err(Error::new(Kind::BadButton).sized(count, most)),
        _ => Ok(text),
    }
}

/// Whether `id` is one word of 1 to `most` characters, none of them a
/// control character or white space: what an action's id is, where a
/// button is given one and where one is read back from a message that
/// carries it.
pub(crate) fn word(id: &str, most: usize) -> bool {
    (1..=most).contains(&id.chars().count())
        && !id
            .chars()
            .any(|letter| letter.is_control() || letter.is_whitespace())
}

impl Vendor {
    /// Whether it shows buttons on a message: Slack, Discord and Teams do;
    /// every other shows none, so a post to it carrying one is refused rather than posted without it.
    #[must_use]
    pub const fn shows_buttons(self) -> bool {
        matches!(self, Self::Slack | Self::Discord | Self::Teams)
    }

    /// The most characters of the URL a link button opens, where the
    /// vendor bounds it: [`MOST_DISCORD_BUTTON_URL_CHARS`] on Discord and
    /// [`MOST_SLACK_BUTTON_URL_CHARS`] on Slack. Teams names no bound of
    /// its own for an `Action.OpenUrl`: the card it is on is held to a
    /// message's bytes, the button's with it.
    #[must_use]
    pub const fn most_button_url(self) -> Option<usize> {
        match self {
            Self::Discord => Some(MOST_DISCORD_BUTTON_URL_CHARS),
            Self::Slack => Some(MOST_SLACK_BUTTON_URL_CHARS),
            Self::Teams
            | Self::Matrix
            | Self::Mastodon
            | Self::Ntfy
            | Self::Gotify
            | Self::Apprise
            | Self::Webhook => None,
        }
    }

    /// The most characters of an action's id:
    /// [`MOST_DISCORD_BUTTON_ID_CHARS`] on Discord, and
    /// [`MOST_BUTTON_ID_CHARS`], Slack's own bound, on every other
    /// vendor.
    #[must_use]
    pub const fn most_button_id(self) -> usize {
        match self {
            Self::Discord => MOST_DISCORD_BUTTON_ID_CHARS,
            Self::Slack
            | Self::Teams
            | Self::Matrix
            | Self::Mastodon
            | Self::Ntfy
            | Self::Gotify
            | Self::Apprise
            | Self::Webhook => MOST_BUTTON_ID_CHARS,
        }
    }
}

impl Target {
    /// `buttons` held to this target: shown by its vendor, at most
    /// [`MOST_BUTTONS`], each link and each action's id within the
    /// vendor's own length, each action's id named once.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where the vendor shows no buttons, an action
    /// carries a value to Discord, which carries none, or one that is no
    /// JSON object to Teams, an action asks to be confirmed on a vendor
    /// but Slack, or a Teams webhook is given an action, whose press
    /// reaches no bot;
    /// [`Kind::TooManyButtons`] where there are more than [`MOST_BUTTONS`];
    /// [`Kind::BadButton`] where a link is longer than
    /// [`Vendor::most_button_url`] or an action's id than
    /// [`Vendor::most_button_id`], with how long it is and how long it
    /// may be, or two actions name one id, which no vendor tells apart, or
    /// an action has no label.
    pub(crate) fn held_buttons(&self, buttons: &[Button]) -> Result<Vec<Button>, Error> {
        let pressed = !(self.vendor == Vendor::Teams && matches!(self.way, Way::Webhook { .. }));
        held_of(self.vendor, pressed, buttons)
    }
}

/// `buttons` held to `vendor`, as [`Target::held_buttons`] holds them,
/// where a press of an action reaches the app, `pressed`, or does not.
///
/// # Errors
///
/// As [`Target::held_buttons`].
pub(crate) fn held_of(
    vendor: Vendor,
    pressed: bool,
    buttons: &[Button],
) -> Result<Vec<Button>, Error> {
    if buttons.is_empty() {
        return Ok(Vec::new());
    }
    if !vendor.shows_buttons() {
        return Err(Error::of(Kind::Unsupported, vendor));
    }
    if buttons.len() > MOST_BUTTONS {
        return Err(Error::of(Kind::TooManyButtons, vendor).sized(buttons.len(), MOST_BUTTONS));
    }
    for (at, button) in buttons.iter().enumerate() {
        let unsupported = match &button.does {
            Does::Action { value, confirm, .. } => {
                let uncarried = match value {
                    None => false,
                    Some(Carried::Object(_)) => vendor == Vendor::Discord,
                    Some(Carried::Plain(_)) => vendor != Vendor::Slack,
                };
                !pressed || uncarried || (vendor != Vendor::Slack && confirm.is_some())
            }
            Does::Link(_) => false,
        };
        if unsupported {
            return Err(Error::of(Kind::Unsupported, vendor));
        }
        // A web address is ASCII, so its bytes are its characters; an
        // id is of any script, and is counted in characters.
        let long = match &button.does {
            Does::Link(url) => past(url.len(), vendor.most_button_url()),
            Does::Action { id, .. } => past(id.chars().count(), Some(vendor.most_button_id())),
        };
        if let Some((size, most)) = long {
            return Err(Error::of(Kind::BadButton, vendor).sized(size, most));
        }
        let again = button.id().is_some_and(|id| {
            buttons
                .iter()
                .take(at)
                .any(|earlier| earlier.id() == Some(id))
        });
        if again || button.label.is_empty() {
            return Err(Error::of(Kind::BadButton, vendor));
        }
    }
    Ok(buttons.to_vec())
}

/// Discord's `components` of `buttons`: rows of five
/// (<https://discord.com/developers/docs/components/reference#action-row>),
/// each button of type 2, a link of style 5 with its `url`, an action of
/// its own style with its `custom_id`; nothing where there are none.
pub(crate) fn discord(buttons: &[Button]) -> Option<New<'_>> {
    if buttons.is_empty() {
        return None;
    }
    let rows = buttons
        .chunks(ROW)
        .map(|row| {
            let row = row
                .iter()
                .map(|button| {
                    let mut written = vec![("type", New::from(2_u8))];
                    match &button.does {
                        Does::Link(url) => written.extend([
                            ("style", New::from(5_u8)),
                            ("label", New::String(&button.label)),
                            ("url", New::String(url)),
                        ]),
                        Does::Action { id, style, .. } => written.extend([
                            ("style", New::from(style.discord())),
                            ("label", New::String(&button.label)),
                            ("custom_id", New::String(id)),
                        ]),
                    }
                    New::Object(written)
                })
                .collect();
            New::Object(vec![
                ("type", New::from(1_u8)),
                ("components", New::Array(row)),
            ])
        })
        .collect();
    Some(New::Array(rows))
}

/// Slack's text object of `text`, plain
/// (<https://docs.slack.dev/reference/block-kit/composition-objects/text-object/>).
fn plain(text: &str) -> New<'_> {
    New::Object(vec![
        ("type", New::String("plain_text")),
        ("text", New::String(text)),
    ])
}

/// Slack's `actions` block of `buttons`
/// (<https://docs.slack.dev/reference/block-kit/blocks/actions-block/>),
/// each a `button` with its label as plain text, a link's `url`, an
/// action's `action_id`, its `value` where it carries one, its style where
/// it is not the plain one and the dialog that confirms it where it asks;
/// nothing where there are none.
pub(crate) fn slack(buttons: &[Button]) -> Option<New<'_>> {
    if buttons.is_empty() {
        return None;
    }
    let elements = buttons
        .iter()
        .map(|button| {
            let mut written = vec![
                ("type", New::String("button")),
                ("text", plain(&button.label)),
            ];
            match &button.does {
                Does::Link(url) => written.push(("url", New::String(url))),
                Does::Action {
                    id,
                    style,
                    value,
                    confirm,
                } => {
                    written.push(("action_id", New::String(id)));
                    if let Some(value) = value {
                        written.push(("value", New::String(value.text())));
                    }
                    if let Some(named) = style.slack() {
                        written.push(("style", New::String(named)));
                    }
                    if let Some(confirm) = confirm {
                        written.push(("confirm", confirm.slack(*style)));
                    }
                }
            }
            New::Object(written)
        })
        .collect();
    Some(New::Object(vec![
        ("type", New::String("actions")),
        ("elements", New::Array(elements)),
    ]))
}

/// The `actions` of a Teams card of `buttons`, and the card version that
/// holds them: a link as `Action.OpenUrl`, an action as `Action.Execute`
/// naming its id as its `verb`, its value as its `data` and its style where
/// it is not the plain one
/// (<https://learn.microsoft.com/en-us/microsoftteams/platform/task-modules-and-cards/cards/cards-actions>),
/// in a card of [`EXECUTING_VERSION`] where any executes; nothing, and
/// `version`, where there are no buttons.
pub(crate) fn teams<'a>(buttons: &'a [Button], version: &'a str) -> (Option<New<'a>>, &'a str) {
    if buttons.is_empty() {
        return (None, version);
    }
    let mut executes = false;
    let actions = buttons
        .iter()
        .map(|button| match &button.does {
            Does::Link(url) => New::Object(vec![
                ("type", New::String("Action.OpenUrl")),
                ("title", New::String(&button.label)),
                ("url", New::String(url)),
            ]),
            Does::Action {
                id, style, value, ..
            } => {
                executes = true;
                let mut written = vec![
                    ("type", New::String("Action.Execute")),
                    ("title", New::String(&button.label)),
                    ("verb", New::String(id)),
                ];
                if let Some(value) = value {
                    written.push(("data", New::Raw(value.text())));
                }
                if let Some(style) = style.teams() {
                    written.push(("style", New::String(style)));
                }
                New::Object(written)
            }
        })
        .collect();
    let version = if executes { EXECUTING_VERSION } else { version };
    (Some(New::Array(actions)), version)
}

#[cfg(test)]
mod tests;
