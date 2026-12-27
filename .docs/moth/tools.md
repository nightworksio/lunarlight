# Tools for assistants

[`lunarlight-moth-mcp`](../../crates/lunarlight-moth-mcp/README.md) lets an
assistant call functions of your application, over the
[Model Context Protocol](https://modelcontextprotocol.io). You list each
function, and one route answers for all of them.

| Part | What it is |
|---|---|
| `Mcp` | the server: who it is, its limits, where it listens, its tools |
| `About` | what a tool is listed as: it `reads`, `adds` or `destroys` |
| `Input<T>` | what a client called a tool with, as a type of yours |
| `Structured<T>` | what a tool gives, as a type of yours |
| `ToolError` | why a tool failed, `shown` to the client or `hidden` |
| `Mounted` | the route, with JSON answers or with a stream |

## A tool

A tool is an `async fn`. What the client gives is its first argument, and
the rest are extractors, as a handler's are:

<!-- from: crates/lunarlight-moth-mcp/src/lib.rs -->

```rust
async fn forecast(
    Input(City { city }): Input<City>,
    Part(rainy): Part<Arc<Vec<String>>>,
) -> Result<&'static str, ToolError> {
    match city.as_str() {
        "" => Err(ToolError::shown("Name a city.")),
        city if rainy.iter().any(|rainy| rainy == city) => Ok("Rain."),
        _ => Ok("Sun."),
    }
}

let info = Info::new("weather", "1.0.0");
let tools = Mcp::new(info, Limits::new(), Listening::here(8080))
    .tool(About::reads("forecast", "Says the weather in a city."), forecast)?;
let rainy = Arc::new(vec!["Utrecht".to_owned()]);
let app = App::new(Context { rainy }).mcp::<Anyone>("/mcp", tools)?;
```

`City` is a [`Typed`](contracts.md), so its schema is listed with the tool
and every call is held to it before your function runs.

Say what a tool does to the world: a client asks a person before it calls
one that `adds` or `destroys`. Add `repeatable` where a second call changes
nothing more, and `reaching_out` where it touches what you do not keep.

## Who may call

The type between `mcp::<` and `>` is the guard: an extractor of yours, asked
before a post is read. `Anyone` lets everybody in, and says so where you
mount the server.

For a server on the internet, name [`AccessToken`](auth.md#access-tokens-of-a-sign-in-server)
with the scopes a caller needs, so a post without one is answered `401` and
told where to get one. A tool that not everyone may call takes an extractor
of its own, such as an `AccessToken` of more scopes:

<!-- from: crates/lunarlight-moth-tokio/tests/tools.rs -->

```rust
async fn write(_: AccessToken<Writes>) -> &'static str {
    "written"
}
```

`Listening` is where your clients reach the server, its name and port. A
page that rebinds a name to a server on its visitor's machine is refused by
it. A page of another site that may call is named with `Mcp::origin`.

## When a tool fails

`?` on any error hides it: the client reads that the tool failed, and your
log says why. Write `ToolError::shown` for words an assistant should read:

<!-- from: crates/lunarlight-mcp/src/typed/gives.rs -->

```rust
async fn seats(flight: &str) -> Result<String, ToolError> {
    let number: u16 = match flight.strip_prefix("KL") {
        Some(number) => number.parse()?,
        None => return Err(ToolError::shown("A flight is named as `KL1234` is.")),
    };
    Ok(format!("{number} has three seats left."))
}
```

## Progress

A tool that takes a while takes a `Progress` and calls `come` as it goes.
Mount its server with `mcp_streamed`: a client that asks for progress is
answered with a stream. The application then holds a connection, so it runs
on a native process or on Workers.

What the server speaks, and what it leaves out, is in
[Moth's tools](../spec/moth-mcp.md).
