//! Work done at once, a bounded number of pieces of it at a time, on any
//! host: it is polled and never spawned.

use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::task::Poll;

/// What each of `work` answers, at most `most` of them under way at once
/// and at least one, in the order they are done.
///
/// A piece of work is taken from `work` only once a place is free, so an
/// iterator that ends early leaves the rest unbegun, and one piece that
/// waits holds one place.
pub(crate) async fn at_once<F: Future>(
    work: impl Iterator<Item = F>,
    most: usize,
) -> Vec<F::Output> {
    let mut left = work;
    let mut places: Vec<Option<Pin<Box<F>>>> = Vec::new();
    places.resize_with(most.max(1), || None);
    let mut done = Vec::new();
    poll_fn(|context| {
        let mut waiting = false;
        for place in &mut places {
            // The place's own work first, then whatever is left, until one
            // has to be waited for or nothing is.
            for mut one in place.take().into_iter().chain(left.by_ref().map(Box::pin)) {
                match one.as_mut().poll(context) {
                    Poll::Ready(output) => done.push(output),
                    Poll::Pending => {
                        *place = Some(one);
                        waiting = true;
                        break;
                    }
                }
            }
        }
        if waiting {
            Poll::Pending
        } else {
            Poll::Ready(())
        }
    })
    .await;
    done
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use lunarlight_testkit::answered;

    use super::*;

    /// Waits `turns` turns, and answers `name`.
    async fn after(turns: usize, name: usize) -> usize {
        let mut left = turns;
        poll_fn(|context| {
            if left == 0 {
                return Poll::Ready(());
            }
            left = left.saturating_sub(1);
            context.waker().wake_by_ref();
            Poll::Pending
        })
        .await;
        name
    }

    /// `future`, polled until it is done, a hundred times at most.
    fn within<F: Future>(future: F) -> Option<F::Output> {
        let mut future = Box::pin(future);
        let mut context = std::task::Context::from_waker(std::task::Waker::noop());
        (0..100).find_map(|_| match future.as_mut().poll(&mut context) {
            Poll::Ready(output) => Some(output),
            Poll::Pending => None,
        })
    }

    #[test]
    fn what_waits_holds_one_place_and_the_rest_goes_on() {
        let turns = [50, 0, 1, 0, 2];
        let work = turns
            .iter()
            .zip(0..)
            .map(|(turns, name)| after(*turns, name));
        assert_eq!(within(at_once(work, 2)), Some(vec![1, 2, 3, 4, 0]));
    }

    #[test]
    fn no_more_are_under_way_than_there_are_places() {
        for (most, held) in [(3, 3), (1, 1), (0, 1)] {
            let (under_way, highest) = (AtomicUsize::new(0), AtomicUsize::new(0));
            let work = (0..7).map(|name| {
                let (under_way, highest) = (&under_way, &highest);
                async move {
                    let begun = under_way.fetch_add(1, Ordering::SeqCst);
                    highest.fetch_max(begun.saturating_add(1), Ordering::SeqCst);
                    after(2, name).await;
                    under_way.fetch_sub(1, Ordering::SeqCst);
                }
            });
            assert_eq!(within(at_once(work, most)).map(|done| done.len()), Some(7));
            assert_eq!(highest.load(Ordering::SeqCst), held);
        }
    }

    #[test]
    fn no_work_is_done_at_once() {
        let work = std::iter::empty::<std::future::Ready<()>>();
        assert_eq!(answered(at_once(work, 4)).unwrap().len(), 0);
    }
}
