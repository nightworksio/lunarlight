//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Whole};

/// A glob is a pattern of the paths of files, such as `*.rs`.
pub(crate) fn kind_too_long(length: impl Into<Whole>, most: impl Into<Whole>) -> Message<'static> {
    let length: Whole = length.into();
    let most: Whole = most.into();
    let english = if length.get() == 1 && most.get() == 1 {
        format!("the glob is {length} byte long, and at most {most} is read")
    } else if length.get() == 1 {
        format!("the glob is {length} byte long, and at most {most} are read")
    } else if most.get() == 1 {
        format!("the glob is {length} bytes long, and at most {most} is read")
    } else {
        format!("the glob is {length} bytes long, and at most {most} are read")
    };
    Message::new("glob.kind.too_long", english)
        .public("length", length)
        .public("most", most)
}

/// A glob is a pattern of the paths of files, such as `*.rs`. It is said of the glob, or of a path held to stay below a directory.
pub(crate) const fn kind_absolute() -> Message<'static> {
    Message::plain("glob.kind.absolute", "it starts at the root of a file system, not below it")
}

/// A glob is a pattern of the paths of files, such as `*.rs`. It is said of the glob, or of a path held to stay below a directory. A segment is a part between two slashes.
pub(crate) const fn kind_parent() -> Message<'static> {
    Message::plain("glob.kind.parent", "a segment of it is `..`, which climbs out of its root")
}

/// A glob is a pattern of the paths of files, such as `*.rs`. It is said of the glob, or of a path held to stay below a directory.
pub(crate) const fn kind_backslash() -> Message<'static> {
    Message::plain("glob.kind.backslash", "it holds a `\\`, which one file system reads as a separator and another does not")
}

/// A glob is a pattern of the paths of files, such as `*.rs`. A class is a list of characters a glob takes at one place, such as `[abc]`.
pub(crate) const fn kind_unclosed() -> Message<'static> {
    Message::plain("glob.kind.unclosed", "a class of it opens with `[` and never closes")
}

/// A glob is a pattern of the paths of files, such as `*.rs`. A class is a list of characters a glob takes at one place, such as `[abc]`.
pub(crate) const fn kind_backward() -> Message<'static> {
    Message::plain("glob.kind.backward", "a range of a class of it ends below where it starts, and holds nothing")
}

/// A glob is a pattern of the paths of files, such as `*.rs`. A slot is a place of a glob with a name, such as `{to}`, which takes a text. `word` is the one form a slot can be written with.
pub(crate) fn kind_unknown_form(at: impl Into<Whole>) -> Message<'static> {
    let at: Whole = at.into();
    let english = format!("a slot of it at byte {at} is written with a form other than `word`");
    Message::new("glob.kind.unknown_form", english)
        .public("at", at)
}

/// A glob is a pattern of the paths of files, such as `*.rs`. A class is a list of characters a glob takes at one place, such as `[abc]`.
pub(crate) const fn kind_unfilled() -> Message<'static> {
    Message::plain("glob.kind.unfilled", "a `?`, a class or a word of the glob has no text to be written back with")
}

/// A glob is a pattern of the paths of files, such as `*.rs`. A wildcard is a sign of a glob that stands for any text, such as `*`.
pub(crate) const fn kind_slash() -> Message<'static> {
    Message::plain("glob.kind.slash", "a text given a wildcard within a segment holds a `/`")
}

/// A glob is a pattern of the paths of files, such as `*.rs`. A slot is a place of a glob with a name, such as `{to}`, which takes a text.
pub(crate) fn kind_slot_too_long(length: impl Into<Whole>, most: impl Into<Whole>) -> Message<'static> {
    let length: Whole = length.into();
    let most: Whole = most.into();
    let english = if length.get() == 1 {
        format!("a text given a slot is {length} byte long, and a slot takes at most {most}")
    } else {
        format!("a text given a slot is {length} bytes long, and a slot takes at most {most}")
    };
    Message::new("glob.kind.slot_too_long", english)
        .public("length", length)
        .public("most", most)
}

/// A glob is a pattern of the paths of files, such as `*.rs`. A wildcard is a sign of a glob that stands for any text, such as `*`.
pub(crate) const fn kind_untaken() -> Message<'static> {
    Message::plain("glob.kind.untaken", "a text given a wildcard of the glob is not one it takes")
}
