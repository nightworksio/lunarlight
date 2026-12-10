//! What the readers of AWS's JSON share.

use lunarlight_json::{Node, Step, Value};

/// The member `name` of the object `node`, where it has one that is not
/// `null`: AWS leaves out a member it has nothing for, and a writer in
/// another language writes `null` there.
pub(crate) fn member<'a>(node: &Node<'a>, name: &str) -> Option<Node<'a>> {
    node.get(Step::Key(name))
        .filter(|found| found.value() != Value::Null)
}
