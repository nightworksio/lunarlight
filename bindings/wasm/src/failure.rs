//! What the module throws, which is the bridge's failure, and the reading
//! and writing of JSON that the engines' modules here share.

pub use lunarlight_bridge::Failure;

/// The request `json` holds, read as `T`.
#[cfg(any(feature = "redact", feature = "webhook"))]
pub(crate) fn read<'a, T: serde::Deserialize<'a>>(json: &'a str) -> Result<T, Failure> {
    serde_json::from_str(json).map_err(|error| Failure::request(&error))
}

/// `value` as JSON. Nothing that is handed out here can fail to be written:
/// every type is a tree of strings, numbers and lists.
pub(crate) fn written(value: &impl serde::Serialize) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(any(feature = "redact", feature = "webhook"))]
    fn a_request_that_cannot_be_read_says_where_and_not_what() {
        let failure = read::<Vec<u8>>("[1, \"hunter2\"]").unwrap_err();
        assert_eq!(failure.kind, "request");
        assert_eq!(
            failure.to_string(),
            "request: the request cannot be read, at line 1 column 13"
        );
        assert!(!failure.message.contains("hunter2"));
    }

    #[test]
    fn what_is_read_is_what_was_written() {
        #[cfg(any(feature = "redact", feature = "webhook"))]
        assert_eq!(read::<Vec<u8>>("[1,2]"), Ok(vec![1, 2]));
        assert_eq!(written(&vec![1, 2]), "[1,2]");
    }
}
