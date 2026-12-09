//! `lunarlight_forge`'s flows read any answer without stopping the process.
//!
//! The first byte picks the forge, whether the answer has a `Link`, and
//! the call: one issue, pull request, commit or release, a listing of any
//! of them, or a comment written. The second picks the status from a few a
//! forge answers with. With a `Link`, the text up to the first newline is
//! its value and the rest is the body; without, all of it is the body.
//!
//! A listing's next page is below the API it was asked of, and what it
//! found is within the most items it reads. An item read is one that was
//! asked for, and an error has a kind.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_forge::{Api, Error, Flow, Limits, Repository, Step, Which};
use lunarlight_http::{Headers, Response};

/// The statuses the second byte picks from.
const STATUSES: [u16; 8] = [200, 201, 304, 401, 403, 404, 422, 429];

/// The most items a listing reads here, small so that a page reaches it.
const MOST: usize = 3;

/// What a kind's name is written with.
fn named(error: &Error) {
    let kind = error.kind();
    assert!(!kind.is_empty());
    assert!(kind.bytes().all(|byte| byte.is_ascii_lowercase() || byte == b'_'));
    let _ = (error.to_string(), format!("{error:?}"));
}

/// What `flow` makes of `response`, its next page held below `base`.
fn answered<F: Flow<Error = Error>>(mut flow: F, response: Response, base: &str, most: Option<usize>)
where
    F::Output: Found,
{
    flow.start();
    match flow.answer(response) {
        Err(error) => named(&error),
        Ok(Step::Send(next)) => {
            let url = next.url.expose();
            assert!(url.starts_with(&format!("{base}/")), "{}", url.as_str());
        }
        Ok(Step::Done(found)) => {
            if let (Some(most), Some(count)) = (most, found.count()) {
                assert!(count <= most);
            }
            let _ = format!("{:?}", found.count());
        }
    }
}

/// How many items a flow found, where it lists them.
trait Found {
    fn count(&self) -> Option<usize>;
}

impl<T> Found for Option<lunarlight_forge::Listed<T>> {
    fn count(&self) -> Option<usize> {
        self.as_ref().map(|listed| listed.items().len())
    }
}

macro_rules! single {
    ($($type:ty),*) => {$(
        impl Found for Option<$type> {
            fn count(&self) -> Option<usize> {
                None
            }
        }
        impl Found for $type {
            fn count(&self) -> Option<usize> {
                None
            }
        }
    )*};
}

single!(
    lunarlight_forge::Issue,
    lunarlight_forge::PullRequest,
    lunarlight_forge::Commit,
    lunarlight_forge::Release,
    lunarlight_forge::Comment
);

fn repository(pick: u8) -> Repository {
    let api = match pick % 3 {
        0 => Api::github(),
        1 => Api::gitlab(),
        _ => Api::codeberg(),
    };
    let path = if pick % 3 == 1 { "group/sub/app" } else { "acme/app" };
    api.limits(Limits::default().items(MOST).page(2))
        .repository(path)
        .unwrap()
}

fuzz_target!(|data: &[u8]| {
    let [first, second, rest @ ..] = data else {
        return;
    };
    let repository = repository(*first);
    let status = STATUSES[usize::from(*second) % STATUSES.len()];
    let mut headers = Headers::new();
    let body = if first & 0x80 != 0 {
        let split = rest.iter().position(|byte| *byte == b'\n').unwrap_or(rest.len());
        let (link, body) = rest.split_at(split);
        headers.add("Link", String::from_utf8_lossy(link).into_owned().into());
        body.get(1..).unwrap_or_default()
    } else {
        rest
    };
    let response = Response::new(status, headers, body);
    let base = repository.api().base().to_owned();
    match (first >> 2) % 10 {
        0 => answered(repository.issue(7).unwrap(), response, &base, None),
        1 => answered(repository.pull(7).unwrap(), response, &base, None),
        2 => answered(repository.commit("abc").unwrap(), response, &base, None),
        3 => answered(repository.release("v1").unwrap(), response, &base, None),
        4 => answered(repository.issues(Which::All), response, &base, Some(MOST)),
        5 => answered(repository.pulls(Which::Open), response, &base, Some(MOST)),
        6 => answered(repository.commits(None).unwrap(), response, &base, Some(MOST)),
        7 => answered(repository.releases(), response, &base, Some(MOST)),
        8 => answered(
            repository.comment_on_pull(7, "x").unwrap(),
            response,
            &base,
            None,
        ),
        _ => answered(
            repository
                .open_pull(&lunarlight_forge::NewPull::new("t", "h", "main"))
                .unwrap(),
            response,
            &base,
            None,
        ),
    }
});
