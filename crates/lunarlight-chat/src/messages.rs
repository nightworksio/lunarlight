//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Decimal, Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_no_title() -> Message<'static> {
    Message::plain("chat.reason.no_title", "the post has no title")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_bad_link() -> Message<'static> {
    Message::plain("chat.reason.bad_link", "the post's link is not https:// or http:// followed by printable ASCII with no angle bracket")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_bad_url() -> Message<'static> {
    Message::plain("chat.reason.bad_url", "the URL is not https, or plain http to this machine, or has a login or a fragment")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_bad_place() -> Message<'static> {
    Message::plain("chat.reason.bad_place", "the channel, the room or the topic is not one the vendor names")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_bad_language() -> Message<'static> {
    Message::plain("chat.reason.bad_language", "the language is not one Mastodon lists, or is no language tag")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_bad_priority() -> Message<'static> {
    Message::plain("chat.reason.bad_priority", "the priority is not one the vendor takes")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_bad_tag() -> Message<'static> {
    Message::plain("chat.reason.bad_tag", "a tag is not one the vendor takes, or there are too many")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_bad_marker() -> Message<'static> {
    Message::plain("chat.reason.bad_marker", "the marker or the name posts are marked under is not written as one is")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_bad_command() -> Message<'static> {
    Message::plain("chat.reason.bad_command", "the command's prefix is not one word")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_bad_id() -> Message<'static> {
    Message::plain("chat.reason.bad_id", "an id is not one the vendor gives or writes")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_unsupported() -> Message<'static> {
    Message::plain("chat.reason.unsupported", "the target cannot do what is asked of it")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_bad_mention() -> Message<'static> {
    Message::plain("chat.reason.bad_mention", "a mention is not one the vendor writes")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_too_many_mentions() -> Message<'static> {
    Message::plain("chat.reason.too_many_mentions", "the post names more mentions than a message takes")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_markdown() -> Message<'static> {
    Message::plain("chat.reason.markdown", "the Markdown cannot be read")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_too_narrow() -> Message<'static> {
    Message::plain("chat.reason.too_narrow", "a piece of the post that is never cut is longer than a message may be")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_too_many_parts() -> Message<'static> {
    Message::plain("chat.reason.too_many_parts", "the post is cut into more messages than the limits allow")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_no_part() -> Message<'static> {
    Message::plain("chat.reason.no_part", "the thread has no message of that index")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_unthreaded() -> Message<'static> {
    Message::plain("chat.reason.unthreaded", "the id of the message it replies to, or of its thread, is not given")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_no_key() -> Message<'static> {
    Message::plain("chat.reason.no_key", "a Matrix message needs a key of its own, and has none")
}

/// It is said of what a chat is asked. The target is the chat, as the program reaches it, and a token what the chat knows the program by.
pub(crate) const fn reason_no_token() -> Message<'static> {
    Message::plain("chat.reason.no_token", "the request needs a token, and the target holds none")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_rate_limited() -> Message<'static> {
    Message::plain("chat.reason.rate_limited", "the vendor refused for its rate limit")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_auth_failed() -> Message<'static> {
    Message::plain("chat.reason.auth_failed", "the vendor did not take the credential, or it may not post there")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_gone() -> Message<'static> {
    Message::plain("chat.reason.gone", "the webhook or the channel is gone")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_too_large() -> Message<'static> {
    Message::plain("chat.reason.too_large", "the vendor answered that the message is too large")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_down() -> Message<'static> {
    Message::plain("chat.reason.down", "the vendor failed on its side")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_refused() -> Message<'static> {
    Message::plain("chat.reason.refused", "the vendor refused the request")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_unvouched() -> Message<'static> {
    Message::plain("chat.reason.unvouched", "the delivery is not vouched for as its service vouches for one")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_unread() -> Message<'static> {
    Message::plain("chat.reason.unread", "the delivery is not one its service sends in")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_bad_button() -> Message<'static> {
    Message::plain("chat.reason.bad_button", "a button is not one the vendor shows")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_too_many_buttons() -> Message<'static> {
    Message::plain("chat.reason.too_many_buttons", "the message carries more buttons than the vendor shows")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_bad_name() -> Message<'static> {
    Message::plain("chat.reason.bad_name", "the name is not one the vendor takes")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_too_many_choices() -> Message<'static> {
    Message::plain("chat.reason.too_many_choices", "more choices, options or commands are given than the vendor takes")
}

/// It is said of a post to a chat, and the vendor is the one that runs the chat.
pub(crate) const fn reason_bad_profile() -> Message<'static> {
    Message::plain("chat.reason.bad_profile", "the profile does not keep what the vendor's own profile keeps")
}

/// The body is what is sent to a program that takes JSON. JSON is the name of a format, and stays as it is.
pub(crate) const fn reason_bad_payload() -> Message<'static> {
    Message::plain("chat.reason.bad_payload", "the body is not JSON that says one thing within its bounds")
}

/// The reason is why a bot did something, which a server's log keeps.
pub(crate) const fn reason_bad_reason() -> Message<'static> {
    Message::plain("chat.reason.bad_reason", "the reason is blank, too long or not written on one line")
}

/// What is one of the messages under `reason`, or one around it. The vendor is the chat's name, such as Slack, and stays as it is.
pub(crate) fn part_vendor<'m>(vendor: &'m str, what: &'m dyn Says) -> Message<'m> {
    let english = format!("{vendor}: {what}");
    Message::new("chat.part.vendor", english)
        .public("vendor", vendor)
        .public("what", what.said())
}

/// What is one of the messages under `reason`. The webhook is an address of the reader's own that takes posts, and not a chat with a name.
pub(crate) fn part_webhook(what: &dyn Says) -> Message<'_> {
    let english = format!("a webhook: {what}");
    Message::new("chat.part.webhook", english)
        .public("what", what.said())
}

/// What is one of the messages under `reason`. The reason is the Markdown reader's name for what it could not read, and stays as it is.
pub(crate) fn part_markdown<'m>(what: &'m dyn Says, reason: &'m str) -> Message<'m> {
    let english = format!("{what} ({reason})");
    Message::new("chat.part.markdown", english)
        .public("what", what.said())
        .public("reason", reason)
}

/// What is one of the messages under `reason`, or one around it. The status is the HTTP status the vendor answered with.
pub(crate) fn part_status(what: &dyn Says, status: impl Into<Whole>) -> Message<'_> {
    let status: Whole = status.into();
    let english = format!("{what} ({status})");
    Message::new("chat.part.status", english)
        .public("what", what.said())
        .public("status", status)
}

/// What is one of the messages under `reason`, or one around it. The status is the HTTP status the vendor answered with, and the code the vendor's own word for it.
pub(crate) fn part_status_code<'m>(what: &'m dyn Says, status: impl Into<Whole>, code: &'m str) -> Message<'m> {
    let status: Whole = status.into();
    let english = format!("{what} ({status} {code})");
    Message::new("chat.part.status_code", english)
        .public("what", what.said())
        .public("status", status)
        .private("code", code)
}

/// What is one of the messages under `reason`, or one around it. Needed is the scopes the vendor said a token needs, as the vendor names them.
pub(crate) fn part_needed<'m>(what: &'m dyn Says, needed: &'m str) -> Message<'m> {
    let english = format!("{what}, needing {needed}");
    Message::new("chat.part.needed", english)
        .public("what", what.said())
        .public("needed", needed)
}

/// What is one of the messages under `reason`, or one around it. The seconds are how long the vendor asked to wait.
pub(crate) fn part_wait<'m>(what: &'m dyn Says, seconds: Decimal<'m>) -> Message<'m> {
    let english = format!("{what}, and asked to wait {seconds} s");
    Message::new("chat.part.wait", english)
        .public("what", what.said())
        .public("seconds", seconds)
}

/// What is one of the messages under `reason`, or one around it. The count is a length in what the vendor counts its bound in.
pub(crate) fn part_sizes(what: &dyn Says, count: impl Into<Whole>, most: impl Into<Whole>) -> Message<'_> {
    let count: Whole = count.into();
    let most: Whole = most.into();
    let english = format!("{what}: it is {count}, and may be {most}");
    Message::new("chat.part.sizes", english)
        .public("what", what.said())
        .public("count", count)
        .public("most", most)
}

/// What is one of the messages under `reason`, or one around it.
pub(crate) fn part_mentions(what: &dyn Says, count: impl Into<Whole>, most: impl Into<Whole>) -> Message<'_> {
    let count: Whole = count.into();
    let most: Whole = most.into();
    let english = format!("{what}: it is {count} mentions, and may be {most}");
    Message::new("chat.part.mentions", english)
        .public("what", what.said())
        .public("count", count)
        .public("most", most)
}

/// What is one of the messages under `reason`, or one around it.
pub(crate) fn part_messages(what: &dyn Says, count: impl Into<Whole>, most: impl Into<Whole>) -> Message<'_> {
    let count: Whole = count.into();
    let most: Whole = most.into();
    let english = format!("{what}: it is {count} messages, and may be {most}");
    Message::new("chat.part.messages", english)
        .public("what", what.said())
        .public("count", count)
        .public("most", most)
}

/// What is one of the messages under `reason`, or one around it.
pub(crate) fn part_buttons(what: &dyn Says, count: impl Into<Whole>, most: impl Into<Whole>) -> Message<'_> {
    let count: Whole = count.into();
    let most: Whole = most.into();
    let english = format!("{what}: it is {count} buttons, and may be {most}");
    Message::new("chat.part.buttons", english)
        .public("what", what.said())
        .public("count", count)
        .public("most", most)
}

/// A chat is a service such as Slack, Discord, Matrix or Mastodon.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unasked() -> Sentence<'static> {
    Sentence::plain("chat.explained.unasked", "Nothing was sent to the chat.")
}

/// A chat is a service such as Slack, Discord, Matrix or Mastodon.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unposted() -> Sentence<'static> {
    Sentence::plain("chat.explained.unposted", "The chat did not take the message, and no one reads it.")
}

/// It is said of what came in from a chat, such as a command.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unheard() -> Sentence<'static> {
    Sentence::plain("chat.explained.unheard", "Nothing it asks is done, and no answer is sent.")
}

/// A marker is what a post is marked with, to be found again.
#[cfg(feature = "problem")]
pub(crate) const fn explained_post_what() -> Sentence<'static> {
    Sentence::plain("chat.explained.post.what", "The post's title, its link or its marker is not one a chat shows.")
}

/// https:// and http:// are written as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_post_todo() -> Sentence<'static> {
    Sentence::plain("chat.explained.post.todo", "Give the post a title, a link that is https:// or http:// with its address percent-encoded, and a marker, and a name to mark under, of lower-case letters and digits.")
}

/// A mention names a person or a group in a message.
#[cfg(feature = "problem")]
pub(crate) const fn explained_mention_what() -> Sentence<'static> {
    Sentence::plain("chat.explained.mention.what", "The post mentions someone the chat cannot mention.")
}

/// Slack, Discord and Mastodon are chats, and their names stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_mention_todo() -> Sentence<'static> {
    Sentence::plain("chat.explained.mention.todo", "Name each person or group by the chat's own id for them, a group only on Slack and Discord, no one on Mastodon, and at most 100 of them.")
}

/// A webhook is an address a chat takes posts at.
#[cfg(feature = "problem")]
pub(crate) const fn explained_request_what() -> Sentence<'static> {
    Sentence::plain("chat.explained.request.what", "The webhook, the API, the channel, the room, the language, the priority, the tag or the command is not one a request is written for.")
}

/// HTTPS is the secured form of HTTP.
#[cfg(feature = "problem")]
pub(crate) const fn explained_request_todo() -> Sentence<'static> {
    Sentence::plain("chat.explained.request.todo", "Give the webhook's URL as the chat shows it, an API by its HTTPS URL, a channel, a room or a topic by its id, a language as two or three lower-case letters, a priority and tags the chat takes, and a command's prefix as one word.")
}

/// A thread is a message and the answers to it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_thread_what() -> Sentence<'static> {
    Sentence::plain("chat.explained.thread.what", "The message is asked for out of its thread.")
}

/// Matrix and Discord are chats, and their names stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_thread_todo() -> Sentence<'static> {
    Sentence::plain("chat.explained.thread.todo", "Send the messages of a thread in order, to the target that cut it, each with the answers to those before it, give a Matrix post a key, and write each Discord id as Discord writes one.")
}

/// A profile is how a post is written in a chat's markup.
#[cfg(feature = "problem")]
pub(crate) const fn explained_profile_what() -> Sentence<'static> {
    Sentence::plain("chat.explained.profile.what", "The post's profile does not write the chat's markup safely.")
}

/// The signs between quotes are written as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_profile_todo() -> Sentence<'static> {
    Sentence::plain("chat.explained.profile.todo", "Start the profile from the vendor's own and change only how it looks: its marks to one or two of *, _ or ~, its bullet, tasks and rule to spaces, -, *, +, _, =, ., ,, ;, ?, ^, % and signs such as dashes, bullets, arrows, mathematical operators, box drawing, shapes, dingbats and emoji, and its fences only where the vendor's fences code.")
}

/// A token is what a chat knows a program by, and the target the chat as the program reaches it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_no_token_what() -> Sentence<'static> {
    Sentence::plain("chat.explained.no_token.what", "The request needs a token, and the target holds none.")
}

/// A bot is a program that is a member of a chat. A press is one of a button.
#[cfg(feature = "problem")]
pub(crate) const fn explained_no_token_todo() -> Sentence<'static> {
    Sentence::plain("chat.explained.no_token.todo", "Sign the target with the bot's token, or ask it only for the answers to commands and presses, which need none.")
}

/// The receiver is a program that takes JSON, which is the name of a format and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_payload_what() -> Sentence<'static> {
    Sentence::plain("chat.explained.payload.what", "The body is not JSON a receiver is sent.")
}

/// A byte order mark is an invisible character at the start of a text. MiB is a size, and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_payload_todo() -> Sentence<'static> {
    Sentence::plain("chat.explained.payload.todo", "Write the body with a JSON writer, each key of an object once, with no byte order mark before it, nested at most 64 deep and at most 1 MiB long.")
}

/// The act is what a bot did, such as giving a role, and the audit log where a server keeps who did what.
#[cfg(feature = "problem")]
pub(crate) const fn explained_reason_what() -> Sentence<'static> {
    Sentence::plain("chat.explained.reason.what", "The reason for the act is not one the server's audit log keeps.")
}

/// It is the reason a server's audit log keeps.
#[cfg(feature = "problem")]
pub(crate) const fn explained_reason_todo() -> Sentence<'static> {
    Sentence::plain("chat.explained.reason.todo", "Say why in one line of at most 512 characters.")
}

/// Markdown is the markup the post is written in.
#[cfg(feature = "problem")]
pub(crate) const fn explained_markdown_what() -> Sentence<'static> {
    Sentence::plain("chat.explained.markdown.what", "The post's Markdown cannot be read.")
}

/// The reason is the one the error names.
#[cfg(feature = "problem")]
pub(crate) const fn explained_markdown_todo() -> Sentence<'static> {
    Sentence::plain("chat.explained.markdown.todo", "Write the text as Markdown the reader takes, by the reason the error names.")
}

/// A post is cut into the messages a chat takes.
#[cfg(feature = "problem")]
pub(crate) const fn explained_fit_what() -> Sentence<'static> {
    Sentence::plain("chat.explained.fit.what", "The post does not fit the messages the chat takes.")
}

/// The limits are how long a message may be.
#[cfg(feature = "problem")]
pub(crate) const fn explained_fit_todo() -> Sentence<'static> {
    Sentence::plain("chat.explained.fit.todo", "Shorten the title, the link or the text, or raise the limits where the chat takes more.")
}

/// A chat is a service such as Slack, Discord, Matrix or Mastodon.
#[cfg(feature = "problem")]
pub(crate) const fn explained_later_what() -> Sentence<'static> {
    Sentence::plain("chat.explained.later.what", "The chat asks to be asked again later.")
}

/// The wait is the one the chat asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_later_todo() -> Sentence<'static> {
    Sentence::plain("chat.explained.later.todo", "Send the message again once the wait it asked for has passed.")
}

/// A credential is a token or a webhook the chat issued.
#[cfg(feature = "problem")]
pub(crate) const fn explained_auth_what() -> Sentence<'static> {
    Sentence::plain("chat.explained.auth.what", "The chat did not take the credential, or it may not post there.")
}

/// A token or a webhook is issued by the chat.
#[cfg(feature = "problem")]
pub(crate) const fn explained_auth_todo() -> Sentence<'static> {
    Sentence::plain("chat.explained.auth.todo", "Give a token or a webhook the chat issued, allowed to post where the post goes.")
}

/// A webhook is an address a chat takes posts at.
#[cfg(feature = "problem")]
pub(crate) const fn explained_gone_what() -> Sentence<'static> {
    Sentence::plain("chat.explained.gone.what", "The webhook or the channel is gone.")
}

/// A webhook is an address a chat takes posts at.
#[cfg(feature = "problem")]
pub(crate) const fn explained_gone_todo() -> Sentence<'static> {
    Sentence::plain("chat.explained.gone.todo", "Stop posting to it, and give the webhook or the channel that takes its place.")
}

/// A chat is a service such as Slack, Discord, Matrix or Mastodon.
#[cfg(feature = "problem")]
pub(crate) const fn explained_large_what() -> Sentence<'static> {
    Sentence::plain("chat.explained.large.what", "The chat answered that the message is larger than it takes.")
}

/// The limits are those a post is cut to.
#[cfg(feature = "problem")]
pub(crate) const fn explained_large_todo() -> Sentence<'static> {
    Sentence::plain("chat.explained.large.todo", "Lower the limits the post is cut to, since the chat takes less than they say.")
}

/// A chat is a service such as Slack, Discord, Matrix or Mastodon.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_what() -> Sentence<'static> {
    Sentence::plain("chat.explained.refused.what", "The chat refused the request.")
}

/// The code is the chat's own word for the refusal.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo() -> Sentence<'static> {
    Sentence::plain("chat.explained.refused.todo", "Read the chat's code for the refusal, and change the request or the target.")
}

/// A button is one a message carries.
#[cfg(feature = "problem")]
pub(crate) const fn explained_button_what() -> Sentence<'static> {
    Sentence::plain("chat.explained.button.what", "A button is not one the chat shows.")
}

/// A label is the text on a button.
#[cfg(feature = "problem")]
pub(crate) const fn explained_button_todo() -> Sentence<'static> {
    Sentence::plain("chat.explained.button.todo", "Give each button a label and a link or an id the chat takes, and a message no more buttons than the chat shows.")
}

/// A choice is one a command or an option offers.
#[cfg(feature = "problem")]
pub(crate) const fn explained_name_what() -> Sentence<'static> {
    Sentence::plain("chat.explained.name.what", "A name or a list of choices is not one the chat takes.")
}

/// A role is a group of people in a chat.
#[cfg(feature = "problem")]
pub(crate) const fn explained_name_todo() -> Sentence<'static> {
    Sentence::plain("chat.explained.name.todo", "Name each thread, command, option and role as the chat names one, each once, describe each command and option within the chat's bounds, and offer no more choices, options or commands than it takes.")
}

/// A press is one of a button. To vouch is to sign what is sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unvouched_what() -> Sentence<'static> {
    Sentence::plain("chat.explained.unvouched.what", "What came in is not a command or a press its chat vouched for.")
}

/// A signing secret is what a chat signs with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unvouched_todo() -> Sentence<'static> {
    Sentence::plain("chat.explained.unvouched.todo", "Answer it with a refusal, and check the key, the signing secret or the token it is checked with is the chat's own.")
}
