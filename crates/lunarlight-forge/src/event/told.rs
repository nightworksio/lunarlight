//! What every event says beside what it is of: the forge's own word for
//! what happened, who did it, and the repository it happened in.

use crate::account::Account;

/// The forge's own word for what happened, and who did it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Told {
    pub(super) said: String,
    pub(super) actor: Option<Account>,
}

/// The accessors of a [`Told`] an event holds as `told`.
macro_rules! told {
    ($event:ty) => {
        impl $event {
            /// The forge's own word for what happened, empty where it says
            /// none.
            #[must_use]
            pub fn said(&self) -> &str {
                &self.told.said
            }

            /// Who did it, where the forge names them.
            #[must_use]
            pub const fn actor(&self) -> Option<&$crate::account::Account> {
                self.told.actor.as_ref()
            }
        }
    };
}

/// The accessors of the repository an event holds as `source`.
macro_rules! sourced {
    ($event:ty) => {
        impl $event {
            /// The full path of the repository it happened in.
            #[must_use]
            pub fn repository(&self) -> &str {
                self.source.path()
            }

            /// The repository it happened in, as the delivery describes it:
            /// its id, its page, who may see it and the rest a caller routes
            /// or filters by, each where the forge says.
            #[must_use]
            pub const fn source(&self) -> &$crate::info::RepositoryInfo {
                &self.source
            }
        }
    };
}

pub(super) use {sourced, told};
