//! The match between an enum of PHP's and the crate's enum of the same
//! cases, written from one list of their names.

/// Makes the match between `$enum` and the crate's enum `$crated`, whose
/// cases have the same names. `read` is the crate's case of each, and `of`
/// the case of each of the crate's, or `of_read` where the enum has an `of`
/// of its own: each a match that names every case, so that a case added to
/// one side is a case the build asks for on the other.
///
/// `some of` is for an enum whose crate says its cases may grow, which no
/// match can name every case of: the case of the crate's, or none where PHP
/// has none for it yet.
#[cfg(mirrored)]
macro_rules! mirrored {
    ($enum:ident, $crated:ty, read, [$($case:ident),+ $(,)?]) => {
        impl $enum {
            /// The crate's case this one is.
            pub(crate) const fn read(self) -> $crated {
                type Crated = $crated;
                match self {
                    $(Self::$case => Crated::$case,)+
                }
            }
        }
    };
    ($enum:ident, $crated:ty, read and of, [$($case:ident),+ $(,)?]) => {
        $crate::mirrored::mirrored!($enum, $crated, read, [$($case),+]);
        $crate::mirrored::mirrored!($enum, $crated, of, [$($case),+]);
    };
    ($enum:ident, $crated:ty, read and some of, [$($case:ident),+ $(,)?]) => {
        $crate::mirrored::mirrored!($enum, $crated, read, [$($case),+]);

        impl $enum {
            /// The case the crate's is, or none where PHP has no case for it
            /// yet.
            pub(crate) fn of(crated: $crated) -> Option<Self> {
                $crate::mirrored::case_of(&[$(Self::$case),+], Self::read, &crated)
            }
        }
    };
    ($enum:ident, $crated:ty, $of:ident, [$($case:ident),+ $(,)?]) => {
        impl $enum {
            /// The case the crate's is.
            pub(crate) const fn $of(crated: $crated) -> Self {
                type Crated = $crated;
                match crated {
                    $(Crated::$case => Self::$case,)+
                }
            }
        }
    };
}

#[cfg(mirrored)]
pub(crate) use mirrored;

#[cfg(mirrored_case_of)]
/// The first of `cases` that `read` makes `reason` of, or none where the
/// crate refuses for a reason PHP has no case for yet: a crate's reasons
/// may grow.
pub(crate) fn case_of<C: Copy, R: PartialEq<W>, W: ?Sized>(
    cases: &[C],
    read: impl Fn(C) -> R,
    reason: &W,
) -> Option<C> {
    cases.iter().copied().find(|case| read(*case) == *reason)
}
