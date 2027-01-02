//! How a future of a crate is answered here: polled once, as every port the
//! extension hands a crate answers at once.

/// What `future` answers when it is polled once. Each port it asks answers
/// at once, so a future that waits would wait for ever; it is answered as
/// `waiting`, a refusal the caller names by a value of the crate's that
/// costs nothing to hold.
///
/// # Errors
///
/// The refusal the future answers.
pub(crate) fn at_once<T, E>(
    future: impl Future<Output = Result<T, E>>,
    waiting: E,
) -> Result<T, E> {
    let mut answered = Err(waiting);
    if let std::task::Poll::Ready(answer) = lunarlight_port::poll_once(future) {
        answered = answer;
    }
    answered
}
