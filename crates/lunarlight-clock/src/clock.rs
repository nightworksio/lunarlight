//! Reading the wall clock.
//!
//! Time is a port because a component stamps what it writes and checks what
//! has timed out, and a test that has to wait for a timeout to elapse is a
//! slow test that eventually becomes a flaky one.

use std::sync::Arc;

use jiff::Timestamp;

/// The current instant.
///
/// The answer is a point on the UTC time line, with no zone and no calendar:
/// a component that needs a date asks its caller which zone it is in. A
/// caller that holds a `std::time::SystemTime` converts with
/// `SystemTime::from(timestamp)`, which cannot fail.
///
/// Nothing here promises that a later call answers a later instant. A wall
/// clock is set by its host, and a host steps it back. A component that
/// measures how long something took compares two answers and treats a
/// negative difference as none.
///
/// The trait asks for `Sync` and not for `Send`, as every port does: a
/// component holds its clock by reference, and a reference to a `Sync` value
/// crosses threads. A caller that moves an owned trait object to another
/// thread writes `Box<dyn Clock + Send>`.
pub trait Clock: Sync {
    /// Now.
    fn now(&self) -> Timestamp;
}

/// A borrowed clock is a clock, so a component generic over `Clock` takes
/// `&dyn Clock` as readily as a clock it owns.
impl<C: Clock + ?Sized> Clock for &C {
    fn now(&self) -> Timestamp {
        (**self).now()
    }
}

/// A boxed clock is a clock: this is how a host hands over one it chose at
/// run time.
impl<C: Clock + ?Sized> Clock for Box<C> {
    fn now(&self) -> Timestamp {
        (**self).now()
    }
}

/// A shared clock is a clock. It asks for `Send` as well, because an `Arc`
/// is `Sync` only when what it shares may also be dropped on another thread.
impl<C: Clock + Send + ?Sized> Clock for Arc<C> {
    fn now(&self) -> Timestamp {
        (**self).now()
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use super::*;

    struct Stopped;

    impl Clock for Stopped {
        fn now(&self) -> Timestamp {
            Timestamp::from_second(1_700_000_000).unwrap()
        }
    }

    fn read(clock: impl Clock) -> Timestamp {
        clock.now()
    }

    #[test]
    fn an_owned_clock_answers_as_the_clock_it_owns() {
        let stopped = Timestamp::from_second(1_700_000_000).unwrap();
        let boxed: Box<dyn Clock> = Box::new(Stopped);
        assert_eq!(read(boxed), stopped);
        let sendable: Box<dyn Clock + Send> = Box::new(Stopped);
        assert_eq!(read(sendable), stopped);
        let shared: Arc<dyn Clock + Send> = Arc::new(Stopped);
        assert_eq!(read(Arc::clone(&shared)), stopped);
        assert_eq!(read(shared), stopped);
    }

    #[test]
    fn a_borrowed_clock_answers_as_the_clock_it_borrows() {
        let stopped = Timestamp::from_second(1_700_000_000).unwrap();
        let erased: &dyn Clock = &Stopped;
        assert_eq!(read(erased), stopped);
        assert_eq!(read(&Stopped), stopped);
    }

    #[test]
    fn an_owned_clock_can_be_handed_to_another_thread() {
        fn sendable(clock: impl Clock + Send + 'static) -> Timestamp {
            clock.now()
        }
        let stopped = Timestamp::from_second(1_700_000_000).unwrap();
        let boxed: Box<dyn Clock + Send> = Box::new(Stopped);
        assert_eq!(sendable(boxed), stopped);
        let shared: Arc<dyn Clock + Send> = Arc::new(Stopped);
        assert_eq!(sendable(shared), stopped);
    }

    #[test]
    fn an_instant_becomes_a_system_time_without_failing() {
        // What a caller that kept `SystemTime`, as Lemonfiber's port
        // answered, does with a `Clock`'s answer.
        let wall = SystemTime::from(Stopped.now());
        assert_eq!(
            wall,
            SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000)
        );
    }
}
