//! Why an application does not serve an app.

use std::fmt;

use lunarlight_moth::RouteError;

/// Why an app's routes were not added to an application.
///
/// Each names a path of the application's own, so it is shown: no request
/// writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SpaError {
    /// A route of the application's stands where the app has a file or a
    /// path, so one of the two would never be reached.
    Route(RouteError),
    /// The app was added inside a group whose prefix is not empty. Its paths
    /// are whole: they are the addresses its page names, which the build
    /// wrote.
    Prefixed {
        /// The path as the app has it.
        path: String,
    },
}

impl SpaError {
    /// The error's kind, in `snake_case`: the route's own, or `prefixed`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Route(error) => error.kind(),
            Self::Prefixed { .. } => "prefixed",
        }
    }
}

impl From<RouteError> for SpaError {
    fn from(error: RouteError) -> Self {
        Self::Route(error)
    }
}

impl fmt::Display for SpaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Route(error) => write!(f, "the app cannot be served beside a route: {error}"),
            Self::Prefixed { path } => write!(
                f,
                "the app was added in a group with a prefix, and its path `{path}` is whole"
            ),
        }
    }
}

impl std::error::Error for SpaError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Route(error) => Some(error),
            Self::Prefixed { .. } => None,
        }
    }
}
