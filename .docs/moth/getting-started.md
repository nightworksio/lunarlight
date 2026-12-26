# Getting started with Moth

A minimal application on a native process, and a test of it that runs no
server.

## Add the crates

Nothing is published before 0.1, so take the crates from git:

```toml
[dependencies]
lunarlight-moth = { git = "https://github.com/nightworksio/lunarlight" }
lunarlight-moth-tokio = { git = "https://github.com/nightworksio/lunarlight" }
tokio = { version = "1", features = ["macros", "rt"] }
http = "1"

[dev-dependencies]
lunarlight-port = { git = "https://github.com/nightworksio/lunarlight" }
```

Once 0.1 is out, `cargo add lunarlight-moth lunarlight-moth-tokio` does
the same.

## A minimal application

The context holds what the handlers use, here the database the host
opened. `Host::open` reads its configuration, `Host::serve` runs the
application until the process is told to stop.

<!-- from: crates/lunarlight-moth-tokio/src/lib.rs -->

```rust
use lunarlight_moth::{App, Holds, Part};
use lunarlight_moth_tokio::{Config, Host, Store};
use lunarlight_secret::EnvSecrets;

/// The application's context: the database the host opened.
struct Context {
    store: Store,
}

impl Holds<Store> for Context {
    fn part(&self) -> Store {
        self.store.clone()
    }
}

async fn health(Part(_store): Part<Store>) -> &'static str {
    "ok"
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::from_secrets(&EnvSecrets::from_env()).await?;
    let host = Host::open(config).await?;
    let context = Context { store: host.store() };
    let app = App::new(context).get("/health", health)?;
    host.serve(app).await?;
    Ok(())
}
```

## Run it

`Config::from_secrets` reads three settings, each from a variable of its
name:

| Variable | What it says |
|---|---|
| `DATABASE_URL` | the database: `postgres://…`, `sqlite:data/app.db` or `sqlite::memory:` |
| `LISTEN` | the whole address to listen on, such as `[::]:8080` |
| `PORT` | otherwise, a port, on every address of the machine |

Without `LISTEN` or `PORT`, it listens on `127.0.0.1:8080`.

```bash
DATABASE_URL=sqlite::memory: cargo run
curl http://127.0.0.1:8080/health
```

TLS is the job of the proxy in front of the process. The host speaks
HTTP/1.1, and [HTTP/2 where you name it](hosts.md#a-native-process).

## Test it without a server

`TestHost` runs an application in the test's own process, as every host
runs it: its start steps, its guards and its pipeline.

<!-- from: crates/lunarlight-moth/src/test_host.rs -->

```rust
use std::task::Poll;

use lunarlight_moth::{App, TestHost};

async fn hello() -> &'static str {
    "hello"
}

let app = App::new(()).get("/hello", hello)?;
let Poll::Ready(host) = lunarlight_port::poll_once(TestHost::start(app)) else {
    return Err("an application with no start steps starts when it is first polled".into());
};
let request = http::Request::get("/hello").header("host", "localhost").body(Vec::new())?;
let Poll::Ready(answer) = lunarlight_port::poll_once(host?.answer(request)) else {
    return Err("a handler that answers at once answers when it is first polled".into());
};
assert_eq!(answer.status(), 200);
assert_eq!(answer.body(), b"hello");
```

[Testing](testing.md) says more: the fakes of every port, a recorded
service, and the shared suite every host passes.

## Next

- [Routing and handlers](routing.md), for everything a request can
  carry and a handler can answer.
- [The hosts](hosts.md), to run the same application on Workers, Spin,
  Fastly or Lambda.
- [SQL](sql.md), for statements and migrations over the host's database.
