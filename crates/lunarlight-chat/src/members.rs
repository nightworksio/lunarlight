//! How a member of a vendor's answer is read: by its name, as text, and as
//! a list, where a list is there only as an array. Every reader of the
//! crate takes its members through here, so a member written as something
//! else is refused in one place and alike everywhere.

use lunarlight_json::{Node, Step, Value};

/// The member `name` of the object `node`.
pub(crate) fn at<'a>(node: &Node<'a>, name: &str) -> Option<Node<'a>> {
    node.get(Step::Key(name))
}

/// The elements of `node`, where it is an array. Every vendor writes a
/// list as one, so a scalar or an object where a list belongs is a garbled
/// answer, not an empty list: walked as one, it would say a channel has no
/// overwrites or a member holds no roles where the vendor said neither.
pub(crate) fn items<'a>(node: &Node<'a>) -> Option<impl Iterator<Item = Node<'a>> + use<'a>> {
    match node.value() {
        Value::Array(list) => Some(list.items()),
        _ => None,
    }
}

/// The elements of the list `name` of `node`, where it is there and is a
/// list, as [`items`] reads one.
pub(crate) fn list_at<'a>(
    node: &Node<'a>,
    name: &str,
) -> Option<impl Iterator<Item = Node<'a>> + use<'a>> {
    items(&at(node, name)?)
}

/// The elements of the list `name` of `node`, where the vendor leaves out
/// a list that would be empty: none where it is not there, and nothing
/// where it is there and is no list, as [`items`] says.
pub(crate) fn optional_list_at<'a>(node: &Node<'a>, name: &str) -> Option<Vec<Node<'a>>> {
    at(node, name).map_or_else(|| Some(Vec::new()), |list| Some(items(&list)?.collect()))
}

/// The member `name` of the object `node`, where it is a whole number
/// that is not negative.
pub(crate) fn number(node: &Node<'_>, name: &str) -> Option<u64> {
    match at(node, name)?.value() {
        Value::Number(number) => number.parse().ok(),
        _ => None,
    }
}

/// The text of the member `name` of the object `node`.
pub(crate) fn text_at<'a>(node: &Node<'a>, name: &str) -> Option<&'a str> {
    at(node, name)?.as_str()
}
