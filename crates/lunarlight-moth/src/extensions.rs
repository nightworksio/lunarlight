//! What a part of an application that the core does not know keeps in it,
//! one value of each type, for its host to read.

use std::any::{Any, TypeId};
use std::collections::BTreeMap;

/// Values kept beside an application, one of each type.
///
/// A feature crate adds to an application through an extension trait of
/// its own, and keeps what it adds here, under a type of its own, which no
/// other crate names. The core holds each value and knows none of them,
/// so it names no feature crate, and the compiler checks the one place a
/// value is put and the one it is read: both are in the crate that owns
/// its type.
#[derive(Default)]
pub(crate) struct Extensions {
    held: BTreeMap<TypeId, Box<dyn Any + Send + Sync>>,
}

impl Extensions {
    /// Keeps `value`, in place of any value of its type kept before.
    pub(crate) fn insert<T: Send + Sync + 'static>(&mut self, value: T) {
        self.held.insert(TypeId::of::<T>(), Box::new(value));
    }

    /// The value of type `T`, where one is kept.
    pub(crate) fn get<T: 'static>(&self) -> Option<&T> {
        self.held
            .get(&TypeId::of::<T>())
            .and_then(|held| held.downcast_ref::<T>())
    }

    /// The value of type `T`, to change, where one is kept.
    pub(crate) fn get_mut<T: 'static>(&mut self) -> Option<&mut T> {
        self.held
            .get_mut(&TypeId::of::<T>())
            .and_then(|held| held.downcast_mut::<T>())
    }

    /// The value of type `T`, taken out, where one is kept.
    pub(crate) fn remove<T: 'static>(&mut self) -> Option<T> {
        self.held
            .remove(&TypeId::of::<T>())
            .and_then(|held| held.downcast::<T>().ok())
            .map(|held| *held)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A value of a type of a feature crate's own.
    #[derive(Debug, PartialEq)]
    struct Kept(&'static str);

    #[test]
    fn one_value_of_each_type_is_kept_changed_and_taken() {
        let mut extensions = Extensions::default();
        assert_eq!(extensions.get::<Kept>(), None);
        extensions.insert(Kept("first"));
        extensions.insert(7_u8);
        assert_eq!(extensions.get::<Kept>(), Some(&Kept("first")));
        assert_eq!(extensions.get::<u8>(), Some(&7));
        extensions.insert(Kept("second"));
        assert_eq!(extensions.get::<Kept>(), Some(&Kept("second")));
        assert_eq!(extensions.get::<u8>(), Some(&7));
        if let Some(kept) = extensions.get_mut::<Kept>() {
            kept.0 = "changed";
        }
        assert_eq!(extensions.remove::<Kept>(), Some(Kept("changed")));
        assert_eq!(extensions.remove::<Kept>(), None);
        assert_eq!(extensions.get_mut::<Kept>(), None);
        assert_eq!(extensions.get::<u16>(), None);
        assert_eq!(extensions.remove::<u8>(), Some(7));
    }
}
