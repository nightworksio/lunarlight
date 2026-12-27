//! What the text of a setting is read as.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::PathBuf;

use lunarlight_said::Message;
use lunarlight_secret::Secret;

use crate::messages;

/// A type a setting is read as, from the text it is given as.
///
/// An application writes one for a type of its own, and says what it takes
/// in words, since the refusal of a value never shows it:
///
/// ```
/// use lunarlight_said::Message;
/// use lunarlight_secret::Secret;
/// use lunarlight_settings::Setting;
///
/// #[derive(Debug, PartialEq)]
/// enum Level {
///     Info,
///     Debug,
/// }
///
/// impl Setting for Level {
///     fn expects() -> Message<'static> {
///         Message::plain("acme.level.expects", "info or debug")
///     }
///
///     fn read(text: Secret<String>) -> Option<Self> {
///         match text.expose().as_str() {
///             "info" => Some(Self::Info),
///             "debug" => Some(Self::Debug),
///             _ => None,
///         }
///     }
/// }
///
/// assert_eq!(Level::read(Secret::new("debug".to_owned())), Some(Level::Debug));
/// ```
pub trait Setting: Sized {
    /// What a value has to be, as the end of "it is not": `a whole number
    /// from 0 to 255`. It is shown to whoever sets it, in their language
    /// where the catalog its id is of has it.
    fn expects() -> Message<'static>;

    /// The setting `text` says, or none where it says none.
    ///
    /// The text is held as a secret, as nobody can tell a credential by
    /// its text, and a type that keeps it as another is what decides that
    /// it is none.
    fn read(text: Secret<String>) -> Option<Self>;
}

/// The credential itself, which is shown by its name alone.
impl Setting for Secret<String> {
    fn expects() -> Message<'static> {
        messages::expects_secret()
    }

    fn read(text: Secret<String>) -> Option<Self> {
        Some(text)
    }
}

/// A text that may be shown: one that may not is a `Secret`.
impl Setting for String {
    fn expects() -> Message<'static> {
        messages::expects_text()
    }

    fn read(text: Secret<String>) -> Option<Self> {
        Some(text.expose().clone())
    }
}

/// A path as it is written: whether anything is there is not asked.
impl Setting for PathBuf {
    fn expects() -> Message<'static> {
        messages::expects_path()
    }

    fn read(text: Secret<String>) -> Option<Self> {
        Some(Self::from(text.expose().as_str()))
    }
}

/// Reads each type as its `FromStr` does. The error of that is let go of,
/// as it may quote the value.
macro_rules! parsed {
    ($($type:ty: $expects:expr,)*) => {
        $(
            impl Setting for $type {
                fn expects() -> Message<'static> {
                    $expects
                }

                fn read(text: Secret<String>) -> Option<Self> {
                    text.expose().parse().ok()
                }
            }
        )*
    };
}

parsed! {
    bool: messages::expects_truth(),
    u8: messages::expects_within(u8::MIN, u8::MAX),
    u16: messages::expects_within(u16::MIN, u16::MAX),
    u32: messages::expects_within(u32::MIN, u32::MAX),
    u64: messages::expects_within(u64::MIN, u64::MAX),
    usize: messages::expects_positive(),
    i32: messages::expects_within(i32::MIN, i32::MAX),
    i64: messages::expects_within(i64::MIN, i64::MAX),
    IpAddr: messages::expects_ip(),
    Ipv4Addr: messages::expects_ipv4(),
    Ipv6Addr: messages::expects_ipv6(),
    SocketAddr: messages::expects_address(),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read<T: Setting>(text: &str) -> Option<T> {
        T::read(Secret::named("NAME", text))
    }

    #[test]
    fn a_text_a_path_and_a_secret_are_what_was_given() {
        assert_eq!(read::<String>(" a "), Some(" a ".to_owned()));
        assert_eq!(
            read::<PathBuf>("data/app.db"),
            Some(PathBuf::from("data/app.db"))
        );
        let secret = read::<Secret<String>>("s3cr3t").unwrap();
        assert_eq!(secret.expose(), "s3cr3t");
        assert_eq!(secret.name(), Some("NAME"));
        assert_eq!(
            [
                String::expects(),
                PathBuf::expects(),
                <Secret<String> as Setting>::expects()
            ]
            .map(|expects| expects.to_string()),
            ["a text", "a path", "a secret"]
        );
    }

    #[test]
    fn a_number_is_read_within_the_bounds_it_says() {
        macro_rules! bounds {
            ($($type:ty),*) => {
                $(
                    let (least, most) = (<$type>::MIN, <$type>::MAX);
                    assert_eq!(read::<$type>(&least.to_string()), Some(least));
                    assert_eq!(read::<$type>(&most.to_string()), Some(most));
                    assert_eq!(read::<$type>(&format!("{most}0")), None);
                    assert_eq!(
                        <$type>::expects().to_string(),
                        format!("a whole number from {least} to {most}")
                    );
                )*
            };
        }
        bounds!(u8, u16, u32, u64, i32, i64);
        assert_eq!(read::<usize>("12"), Some(12));
        assert_eq!(read::<usize>("-1"), None);
        assert_eq!(
            usize::expects().to_string(),
            "a whole number that is not negative"
        );
        for text in ["", " 1", "1 ", "1.0", "one"] {
            assert_eq!(read::<u8>(text), None, "{text:?}");
        }
    }

    #[test]
    fn a_truth_is_true_or_false_alone() {
        assert_eq!(read::<bool>("true"), Some(true));
        assert_eq!(read::<bool>("false"), Some(false));
        for text in ["1", "yes", "True", ""] {
            assert_eq!(read::<bool>(text), None, "{text:?}");
        }
        assert_eq!(bool::expects().to_string(), "true or false");
    }

    #[test]
    fn an_address_is_of_its_kind() {
        let four = Ipv4Addr::LOCALHOST;
        let six = Ipv6Addr::LOCALHOST;
        assert_eq!(read::<IpAddr>("127.0.0.1"), Some(four.into()));
        assert_eq!(read::<IpAddr>("::1"), Some(six.into()));
        assert_eq!(read::<Ipv4Addr>("127.0.0.1"), Some(four));
        assert_eq!(read::<Ipv4Addr>("::1"), None);
        assert_eq!(read::<Ipv6Addr>("::1"), Some(six));
        assert_eq!(read::<Ipv6Addr>("127.0.0.1"), None);
        assert_eq!(
            read::<SocketAddr>("[::1]:80"),
            Some(SocketAddr::from((six, 80)))
        );
        assert_eq!(read::<SocketAddr>("localhost:80"), None);
        assert_eq!(IpAddr::expects().to_string(), "an IP address");
        assert_eq!(Ipv4Addr::expects().to_string(), "an IPv4 address");
        assert_eq!(Ipv6Addr::expects().to_string(), "an IPv6 address");
        assert!(
            SocketAddr::expects()
                .to_string()
                .starts_with("an address and a port")
        );
    }
}
