//! Why a native process could not be configured, did not open or did not
//! serve.

use std::error::Error;
use std::fmt;
use std::io;

#[cfg(feature = "host")]
use lunarlight_egress_tokio::BuildError;
use lunarlight_moth::StartError;
#[cfg(feature = "host")]
use lunarlight_moth_queue::NoVisibility;
#[cfg(feature = "host")]
use lunarlight_store::StoreError;
pub use lunarlight_store::address::Unaddressed;

/// Why a native process did not open, or stopped serving before it was
/// told to.
///
/// Its words say what failed and nothing of why: the error it holds,
/// [`Error::source`], may quote what the process reached, and is read by a
/// caller that chooses to.
#[non_exhaustive]
pub enum HostError {
    /// The database could not be opened.
    #[cfg(feature = "host")]
    Store(StoreError),
    /// The egress policy could not be built into a client.
    #[cfg(feature = "host")]
    Egress(BuildError),
    /// A message would be claimed for no time, and be due again at once
    /// for every consumer.
    #[cfg(feature = "host")]
    Visibility(NoVisibility),
    /// The process could not listen for the signals it stops on.
    Signal(io::Error),
    /// The address could not be listened on.
    Bind(io::Error),
    /// The application did not start: a start step of its own failed, or
    /// the one that lays the queues' table out.
    Start(StartError),
    /// The application consumes a queue, and a [`Server`](crate::Server)
    /// has no database whose queues it could poll.
    Unqueued,
}

impl HostError {
    /// The error's kind, in `snake_case`: `store`, `egress`, `visibility`,
    /// `signal`, `bind`, `start` or `unqueued`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            #[cfg(feature = "host")]
            Self::Store(_) => "store",
            #[cfg(feature = "host")]
            Self::Egress(_) => "egress",
            #[cfg(feature = "host")]
            Self::Visibility(_) => "visibility",
            Self::Signal(_) => "signal",
            Self::Bind(_) => "bind",
            Self::Start(_) => "start",
            Self::Unqueued => "unqueued",
        }
    }
}

impl fmt::Display for HostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            #[cfg(feature = "host")]
            Self::Store(_) => "the database could not be opened",
            #[cfg(feature = "host")]
            Self::Egress(_) => "the egress policy could not be built into a client",
            #[cfg(feature = "host")]
            Self::Visibility(_) => "a message of a queue would be claimed for no time",
            Self::Signal(_) => "the signals a process stops on could not be listened for",
            Self::Bind(_) => "the address could not be listened on",
            Self::Start(_) => "the application did not start",
            Self::Unqueued => "the application consumes a queue, and this server polls none",
        })
    }
}

/// Its kind and its words, and not the error it holds.
impl fmt::Debug for HostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HostError")
            .field("kind", &self.kind())
            .field("said", &format_args!("{self}"))
            .finish_non_exhaustive()
    }
}

impl Error for HostError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        let source: &(dyn Error + 'static) = match self {
            #[cfg(feature = "host")]
            Self::Store(error) => error,
            #[cfg(feature = "host")]
            Self::Egress(error) => error,
            #[cfg(feature = "host")]
            Self::Visibility(error) => error,
            Self::Signal(error) | Self::Bind(error) => error,
            Self::Start(error) => error,
            Self::Unqueued => return None,
        };
        Some(source)
    }
}

/// Why a configuration could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ConfigError {
    /// A variable the configuration needs is not set.
    Missing(&'static str),
    /// A variable is set to what it cannot be read as. Its value is not
    /// quoted: it is the environment's, which may hold anything.
    Unreadable(&'static str),
    /// A database's address names no database this host opens.
    Unaddressed {
        /// The address as a secret is shown, by its name alone.
        address: String,
        /// Why.
        why: Unaddressed,
    },
}

impl ConfigError {
    /// The error's kind, in `snake_case`: `missing`, `unreadable` or
    /// `unaddressed`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Missing(_) => "missing",
            Self::Unreadable(_) => "unreadable",
            Self::Unaddressed { .. } => "unaddressed",
        }
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(name) => write!(f, "{name} is not set"),
            Self::Unreadable(name) => write!(f, "{name} cannot be read"),
            Self::Unaddressed { address, why } => write!(f, "{address} {why}"),
        }
    }
}

impl Error for ConfigError {}

#[cfg(test)]
mod tests {
    use super::*;

    /// Why an application that runs a failing step did not start.
    fn failed_start() -> StartError {
        let start = lunarlight_moth::App::new(())
            .starting("migrations", async {
                Err::<(), _>(io::Error::other("postgres://admin:hunter2@db"))
            })
            .start(lunarlight_moth::Runs::nothing());
        // The step fails at once.
        lunarlight_testkit::answered(start).unwrap().unwrap_err()
    }

    #[test]
    fn an_application_whose_queues_nothing_polls_is_refused_for_no_other_error() {
        let refused = HostError::Unqueued;
        assert_eq!(refused.kind(), "unqueued");
        assert_eq!(
            refused.to_string(),
            "the application consumes a queue, and this server polls none"
        );
        assert!(refused.source().is_none());
    }

    #[test]
    fn each_error_names_its_kind_says_what_failed_and_holds_why() {
        let in_use = io::Error::from(io::ErrorKind::AddrInUse).to_string();
        #[cfg(feature = "host")]
        let unchecked = BuildError::Unchecked.to_string();
        let errors = [
            #[cfg(feature = "host")]
            (
                HostError::Store(StoreError::unavailable("connection refused")),
                "store",
                "the database could not be opened",
                StoreError::unavailable("connection refused").to_string(),
            ),
            #[cfg(feature = "host")]
            (
                HostError::Egress(BuildError::Unchecked),
                "egress",
                "the egress policy could not be built into a client",
                unchecked,
            ),
            #[cfg(feature = "host")]
            (
                HostError::Visibility(NoVisibility),
                "visibility",
                "a message of a queue would be claimed for no time",
                NoVisibility.to_string(),
            ),
            (
                HostError::Signal(io::Error::other("no signals here")),
                "signal",
                "the signals a process stops on could not be listened for",
                "no signals here".to_owned(),
            ),
            (
                HostError::Bind(io::Error::from(io::ErrorKind::AddrInUse)),
                "bind",
                "the address could not be listened on",
                in_use,
            ),
            (
                HostError::Start(failed_start()),
                "start",
                "the application did not start",
                "the start step `migrations` failed".to_owned(),
            ),
        ];
        for (error, kind, said, held) in errors {
            assert_eq!(error.kind(), kind);
            assert_eq!(error.to_string(), said);
            assert_eq!(error.source().unwrap().to_string(), held);
            let shown = format!("{error:?}");
            assert_eq!(
                shown,
                format!("HostError {{ kind: {kind:?}, said: {said}, .. }}")
            );
            assert!(!shown.contains("hunter2"));
        }
    }
}
