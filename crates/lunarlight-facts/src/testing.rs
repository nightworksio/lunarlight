//! What the tests of several languages share.

use crate::{Argument, Call, Facts, Kind, Location, Value};

/// What each argument of each call of `facts` is: the parameter it is, as
/// its declaration and its place, or its text.
pub(crate) fn passed<'source>(
    source: &'source str,
    facts: &Facts,
) -> Vec<Vec<Result<(usize, usize), &'source str>>> {
    let text = |at: Location| at.text(source).unwrap();
    let call = |call: &Call| {
        let argument = |argument: &Argument| match argument.value.kind {
            Kind::Parameter { declaration, index } => Ok((declaration, index)),
            _ => Err(text(argument.value.at)),
        };
        call.arguments.iter().map(argument).collect()
    };
    facts.calls.iter().map(call).collect()
}

/// The facts `read` finds in `source`, read on a stack that is enough for
/// the frames of a debug build at the reader's own depth, and not for one
/// frame each time something is repeated.
pub(crate) fn deep(read: fn(&str) -> Facts, source: String) -> Facts {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(move || read(&source))
        .unwrap()
        .join()
        .unwrap()
}

/// `value` written out: a joined value as `+[…]`, a choice as `?[…]`, and
/// anything else as its text.
pub(crate) fn shape(source: &str, value: &Value) -> String {
    let inner = |values: &[Value]| {
        let each: Vec<_> = values.iter().map(|value| shape(source, value)).collect();
        each.join(", ")
    };
    match &value.kind {
        Kind::Joined(values) => format!("+[{}]", inner(values)),
        Kind::Choice(values) => format!("?[{}]", inner(values)),
        _ => value.at.text(source).unwrap().to_owned(),
    }
}
