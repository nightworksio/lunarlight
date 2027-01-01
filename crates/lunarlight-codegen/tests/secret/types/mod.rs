// Generated from a JSON Schema. Edit the schema, not this file.

mod account;
mod account_either;
mod account_level;
mod auth;
mod depths;
mod depths_option;
mod depths_option_key;
mod depths_union;
mod held;
mod login;
mod login_value;
mod token;
mod tokens;

pub use self::account::Account;
pub use self::account_either::AccountEither;
pub use self::account_level::AccountLevel;
pub use self::auth::Auth;
pub use self::depths::Depths;
pub use self::depths_option::DepthsOption;
pub use self::depths_option_key::DepthsOptionKey;
pub use self::depths_union::DepthsUnion;
pub use self::held::Held;
pub use self::login::Login;
pub use self::login_value::LoginValue;
pub use self::token::Token;
pub use self::tokens::Tokens;

/// A value nothing prints: a `Debug` has what stands for it, and an error of
/// reading one says nothing of it. It is written in the JSON as what it is, since
/// that is what is sent, so the JSON itself is never for a log.
#[derive(::std::clone::Clone, ::std::cmp::PartialEq, ::serde::Serialize)]
#[serde(transparent)]
pub struct _Secret<T>(T);

impl<T> _Secret<T> {
    /// `value`, kept out of what is printed.
    pub const fn new(value: T) -> Self {
        Self(value)
    }

    /// The value itself, for what it is for and never for a log.
    pub const fn expose(&self) -> &T {
        &self.0
    }

    /// The value itself, which is then kept no more.
    pub fn into_exposed(self) -> T {
        self.0
    }
}

impl<T> ::std::fmt::Debug for _Secret<T> {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        f.write_str("[REDACTED]")
    }
}

impl<'de, T> ::serde::Deserialize<'de> for _Secret<T>
where
    T: ::serde::Deserialize<'de>,
{
    fn deserialize<D>(deserializer: D) -> ::std::result::Result<Self, D::Error>
    where
        D: ::serde::Deserializer<'de>,
    {
        <T as ::serde::Deserialize<'de>>::deserialize(deserializer)
            .map(Self)
            .map_err(_unsaid)
    }
}

/// The error of reading what holds a secret, in place of serde's own, which has
/// the value it does not take in it.
fn _unsaid<E>(_: E) -> E
where
    E: ::serde::de::Error,
{
    E::custom("a value that holds a secret is not of its type")
}
