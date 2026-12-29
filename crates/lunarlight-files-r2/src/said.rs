//! What R2 says of a call that asking again later may pass.

/// R2's codes, at the end of what it throws, for what asking again later may
/// pass: an internal error, a service that cannot answer now, and too many
/// requests.
const AGAIN: [&str; 3] = ["(10001)", "(10043)", "(10058)"];

/// What workerd throws where the connection to R2 was lost before it
/// answered.
const LOST: &str = "Network connection lost";

/// Whether `said`, the message of what R2 threw, says that it could not
/// answer now, where any other says that it refused.
pub(crate) fn passes(said: &str) -> bool {
    let said = said.trim_end();
    AGAIN.iter().any(|code| said.ends_with(code)) || said.contains(LOST)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_internal_error_a_busy_r2_or_a_lost_connection_passes_and_the_rest_does_not() {
        for said in [
            "get: We encountered an internal error. Please try again. (10001)",
            "put: Service unavailable. (10043) ",
            "list: Reduce your rate of requests. (10058)",
            "Network connection lost.",
        ] {
            assert!(passes(said), "{said}");
        }
        for said in [
            "createMultipartUpload: The specified upload does not exist. (10024)",
            "put: Your proposed upload exceeds the maximum allowed object size. (100100)",
            "(10001) is no code where it stands first",
            "",
        ] {
            assert!(!passes(said), "{said}");
        }
    }
}
