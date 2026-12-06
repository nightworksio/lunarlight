//! The suite of every key-value store, as a component that serves it, which
//! `component.rs` runs in Spin.

#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod component {
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    use lunarlight_rand::SystemRandom;
    use lunarlight_store::{FailedKind, Kv, Stamped, StoreError, Versionstamp};
    use lunarlight_store_spin::{Bucket, Spin, SpinKv};
    use lunarlight_testkit::conformance::kv_conformance;
    use wasip2::exports::http::incoming_handler::{Guest, IncomingRequest, ResponseOutparam};
    use wasip2::http::types::{Fields, OutgoingBody, OutgoingResponse};

    struct Component;

    impl Guest for Component {
        /// Does what the query asks of the store `default`, and answers what came
        /// of it.
        fn handle(request: IncomingRequest, out: ResponseOutparam) {
            let path = request.path_with_query().unwrap_or_default();
            let (_, asked) = path.split_once('?').unwrap_or_default();
            // No executor: the host answers each call before the component runs on.
            let said = match pin!(said(asked)).poll(&mut Context::from_waker(Waker::noop())) {
                Poll::Ready(Ok(said)) => said,
                Poll::Ready(Err(error)) => error.to_string(),
                Poll::Pending => "a call was left waiting".to_owned(),
            };
            answer(out, &said);
        }
    }

    /// Without a query, the suite. Otherwise what one of the writers that `spin.mjs`
    /// sends at once does to the key `<name>`, and whether this one won:
    /// `make=<name>`, `replace=<name>=<versionstamp>` and
    /// `delete=<name>=<versionstamp>`. `read=<name>` answers the versionstamp the
    /// key is at.
    async fn said(asked: &str) -> Result<String, StoreError> {
        let kv = SpinKv::new(Spin::open("default")?, SystemRandom);
        let mut asked = asked.split('=');
        let (what, name, stamp) = (asked.next(), asked.next(), asked.next());
        let key = [
            "lunarlight-race".to_owned(),
            name.unwrap_or_default().to_owned(),
        ];
        let stamp = stamp.map(|stamp| Versionstamp(stamp.to_owned()));
        let won = match (what, stamp) {
            (Some("make"), None) => kv.set_if(&key, b"made".to_vec(), None).await?,
            (Some("replace"), Some(stamp)) => {
                kv.set_if(&key, b"replaced".to_vec(), Some(stamp)).await?
            }
            (Some("delete"), Some(stamp)) => {
                let deleted = kv.delete_if(&key, stamp.clone()).await?;
                deleted.then_some(stamp)
            }
            (Some("read"), None) => {
                let there = kv.get(&key).await?;
                let at = |there: Stamped| format!("at {}", there.versionstamp.0);
                return Ok(there.map_or_else(|| "absent".to_owned(), at));
            }
            _ => return suite(&kv).await,
        };
        Ok(won.map_or_else(|| "lost".to_owned(), |stamp| format!("won {}", stamp.0)))
    }

    /// What failed of the suite, of a key whose row something else wrote, and of
    /// opening a store the manifest does not name.
    async fn suite(kv: &SpinKv<Spin, SystemRandom>) -> Result<String, StoreError> {
        if let Err(failures) = kv_conformance().run(kv).await {
            return Ok(failures.to_string());
        }
        // The host stops where it is asked to count at such a row, so the row is
        // refused before it is, and the store answers afterwards.
        let key = ["lunarlight-of-another".to_owned()];
        Spin::open("default")?.set("lunarlight-of-another~", b"not a count")?;
        for _ in 0..2 {
            match kv.set_if(&key, b"made".to_vec(), None).await {
                Err(refused) if refused.failed() == FailedKind::Refused => {}
                other => return Ok(format!("a row of another was not refused: {other:?}")),
            }
        }
        Ok(match Spin::open("lunarlight-not-given") {
            Err(refused) if refused.failed() == FailedKind::Refused => "it conforms".to_owned(),
            other => format!("a store the component is not given was not refused: {other:?}"),
        })
    }

    /// Answers `said`, or as much of it as the host takes: a part is not what
    /// the test waits for, so it fails on it.
    fn answer(out: ResponseOutparam, said: &str) -> Option<()> {
        let response = OutgoingResponse::new(Fields::new());
        let body = response.body().ok()?;
        ResponseOutparam::set(out, Ok(response));
        let stream = body.write().ok()?;
        for part in said.as_bytes().chunks(4096) {
            stream.blocking_write_and_flush(part).ok()?;
        }
        drop(stream);
        OutgoingBody::finish(body, None).ok()
    }

    wasip2::http::proxy::export!(Component);
}
