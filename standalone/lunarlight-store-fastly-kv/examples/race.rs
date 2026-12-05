//! A Compute service that writes what it is told to, for `tests/service.rs`, which
//! says how to deploy it.

#[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
mod service {
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    use fastly::{Request, Response};
    use lunarlight_rand::SystemRandom;
    use lunarlight_store::{Kv as _, Versionstamp};
    use lunarlight_store_fastly_kv::{Fastly, FastlyKv};

    /// `/<key>/<writer>` makes the key, and `/<key>/<writer>/<versionstamp>` replaces
    /// its value. The answer is `won` and the new versionstamp, `lost`, or the error.
    pub fn answer(request: &Request) -> Response {
        let mut path = request.get_path().split('/').skip(1).map(str::to_owned);
        let key = [path.next().unwrap_or_default()];
        let writer = path.next().unwrap_or_default().into_bytes();
        let expected = path.next().map(Versionstamp);
        let set = Fastly::open("lunarlight-test").and_then(|store| {
            let kv = FastlyKv::overwrite_protection_unproven(store, SystemRandom);
            let set = pin!(kv.set_if(&key, writer, expected));
            match set.poll(&mut Context::from_waker(Waker::noop())) {
                Poll::Ready(set) => set,
                Poll::Pending => Ok(None),
            }
        });
        Response::from_body(match set {
            Ok(Some(stamp)) => format!("won {}\n", stamp.0),
            Ok(None) => "lost\n".to_owned(),
            Err(error) => format!("{error}\n"),
        })
    }
}

fn main() {
    #[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
    service::answer(&fastly::Request::from_client()).send_to_client();
}
