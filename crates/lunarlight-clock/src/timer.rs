//! Waiting for a while to pass.
//!
//! Waiting is a port for the reason the time is: a test that sleeps is slow,
//! and a host decides how a wait is done. It is a port of its own, apart from
//! [`Clock`](crate::Clock), because reading the time needs nothing from an
//! executor and waiting does.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

/// What waits for a while to pass: a heartbeat's interval, or a pause
/// before trying again.
///
/// The method returns `impl Future + Send` and is not an `async fn`, because
/// an `async fn` in a trait cannot promise `Send`, and a host that spawns
/// its work across threads could then use no timer at all. An implementation
/// is usually written as an `async fn` all the same.
///
/// There is no implementation in this crate. A wait that does not block the
/// thread is made by a runtime's timer, the host's `setTimeout` or
/// `wasi:clocks`, and each belongs to the adapter of that host. A host with
/// one thread, whose futures are not `Send`, wraps them at its own edge,
/// where the claim that this is sound is true.
pub trait Timer: Sync {
    /// Completes once `duration` has passed, and not before.
    ///
    /// Dropping the future gives the wait up. A wait of no time at all may
    /// complete at once.
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send;
}

/// A future boxed, as a trait object's methods return one.
pub type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// [`Timer`] as a trait object: every `Timer` is one.
///
/// `Timer` returns a future of a type each implementation names, so it
/// cannot be a `dyn Timer`. This is the same port with the future boxed,
/// for the caller that chooses a timer at run time. The box is paid for only
/// here: code generic over `Timer` never allocates to wait.
///
/// A `dyn DynTimer` is a [`Timer`] again, and so are a reference to one, a
/// `Box` of one and an `Arc` of one, so code written against `impl Timer`
/// takes a trait object with no wrapper type between them.
pub trait DynTimer: Sync {
    /// Completes once `duration` has passed.
    fn sleep_boxed(&self, duration: Duration) -> Boxed<'_, ()>;
}

impl<T: Timer> DynTimer for T {
    fn sleep_boxed(&self, duration: Duration) -> Boxed<'_, ()> {
        Box::pin(self.sleep(duration))
    }
}

impl Timer for dyn DynTimer + '_ {
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
        self.sleep_boxed(duration)
    }
}

/// The trait object a caller moves to another thread is another type to the
/// compiler, and it is a timer as well.
impl Timer for dyn DynTimer + Send + '_ {
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
        self.sleep_boxed(duration)
    }
}

/// A borrowed timer is a timer, so a component generic over `Timer` takes
/// `&dyn DynTimer` as readily as a timer it owns.
impl<T: Timer + ?Sized> Timer for &T {
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
        (**self).sleep(duration)
    }
}

/// A boxed timer is a timer: this is how a host hands over one it chose at
/// run time.
impl<T: Timer + ?Sized> Timer for Box<T> {
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
        (**self).sleep(duration)
    }
}

/// A shared timer is a timer. It asks for `Send` as well, because an `Arc`
/// is `Sync` only when what it shares may also be dropped on another thread.
impl<T: Timer + Send + ?Sized> Timer for Arc<T> {
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
        (**self).sleep(duration)
    }
}

#[cfg(test)]
mod tests {
    use std::future::{pending, ready};
    use std::pin::pin;
    use std::sync::Mutex;
    use std::task::{Context, Poll, Waker};

    use super::*;

    /// A timer that notes each wait it is asked for and waits for none.
    #[derive(Default)]
    struct Noted(Mutex<Vec<Duration>>);

    impl Noted {
        fn asked(&self) -> Vec<Duration> {
            self.0.lock().unwrap().clone()
        }
    }

    impl Timer for Noted {
        fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
            self.0.lock().unwrap().push(duration);
            ready(())
        }
    }

    /// A timer whose wait never ends.
    struct Never;

    impl Timer for Never {
        fn sleep(&self, _: Duration) -> impl Future<Output = ()> + Send {
            pending()
        }
    }

    /// Polls `future` once, with no executor: these timers answer at once
    /// or never.
    fn polled<F: Future>(future: F) -> Poll<F::Output> {
        let mut future = pin!(future);
        future
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
    }

    /// A component as one is written: generic over the port.
    async fn pause(timer: &impl Timer, duration: Duration) {
        timer.sleep(duration).await;
    }

    fn sendable<T: Send>(value: T) -> T {
        value
    }

    const HEARTBEAT: Duration = Duration::from_secs(30);

    #[test]
    fn a_timer_is_asked_for_the_wait_it_was_given() {
        let timer = Noted::default();
        assert_eq!(polled(pause(&timer, HEARTBEAT)), Poll::Ready(()));
        assert_eq!(polled(pause(&timer, Duration::ZERO)), Poll::Ready(()));
        assert_eq!(timer.asked(), [HEARTBEAT, Duration::ZERO]);
    }

    #[test]
    fn a_wait_is_not_over_until_the_timer_says_so() {
        assert_eq!(polled(pause(&Never, HEARTBEAT)), Poll::Pending);
        let erased: &dyn DynTimer = &Never;
        assert_eq!(polled(pause(&erased, HEARTBEAT)), Poll::Pending);
    }

    #[test]
    fn an_erased_timer_waits_as_the_timer_it_erases() {
        let timer = Noted::default();
        let erased: &dyn DynTimer = &timer;
        assert_eq!(polled(erased.sleep_boxed(HEARTBEAT)), Poll::Ready(()));
        assert_eq!(polled(erased.sleep(HEARTBEAT * 2)), Poll::Ready(()));
        assert_eq!(polled(pause(&erased, HEARTBEAT * 3)), Poll::Ready(()));
        assert_eq!(timer.asked(), [HEARTBEAT, HEARTBEAT * 2, HEARTBEAT * 3]);
    }

    #[test]
    fn an_owned_timer_waits_as_the_timer_it_owns() {
        let timer = Arc::new(Noted::default());
        let boxed: Box<dyn DynTimer + '_> = Box::new(&*timer);
        assert_eq!(polled(pause(&boxed, HEARTBEAT)), Poll::Ready(()));
        let sendable: Box<dyn DynTimer + Send + '_> = Box::new(&*timer);
        assert_eq!(polled(pause(&sendable, HEARTBEAT * 2)), Poll::Ready(()));
        let shared: Arc<dyn DynTimer + Send> = Arc::clone(&timer) as _;
        assert_eq!(polled(pause(&shared, HEARTBEAT * 3)), Poll::Ready(()));
        assert_eq!(polled(pause(&timer, HEARTBEAT * 4)), Poll::Ready(()));
        assert_eq!(
            timer.asked(),
            [HEARTBEAT, HEARTBEAT * 2, HEARTBEAT * 3, HEARTBEAT * 4]
        );
    }

    #[test]
    fn a_wait_is_a_future_another_thread_may_take() {
        // What `+ Send` on the port's future buys: a host that spawns its
        // work across threads can wait inside it, through a trait object too.
        let timer = Noted::default();
        assert_eq!(polled(sendable(pause(&timer, HEARTBEAT))), Poll::Ready(()));
        let shared: Arc<dyn DynTimer + Send> = Arc::new(Noted::default());
        let owned = sendable(async move { shared.sleep(HEARTBEAT).await });
        assert_eq!(polled(owned), Poll::Ready(()));
    }
}
