# lunarlight-cassette

Recorded HTTP exchanges: scrubbed, played back to a test, and recorded
through a client of your own, with the engine of the Rust crate
`lunarlight-cassette`, reached through `lunarlight-native`.

```python
from pathlib import Path

from lunarlight.cassette import Cassette, Matching, Replay, Request

cassette = Cassette(Path("tests/notes.cassette").read_text())
replay = Replay(cassette, matching=Matching(paths=["/notes/{id}"]))
response = replay.send(Request("GET", "https://api.example/notes/7"))
replay.finish()  # raises Strayed where the test asked for something else
```

A `Replay` answers each request with what was recorded for the request it
matches: by its method, its URL and its body, and by what `Matching` says. A
request it holds no answer to raises `Unanswered`, as `refused`.

## Recording

A `Recorder` sends each request through your client, a function of a
`Request` that answers a `Response`:

```python
from lunarlight.cassette import Recorder, Response, Unanswered
from lunarlight.secret import Secret, SecretText


def client(request: Request) -> Response:
    url = SecretText.of(request.url).expose()
    headers = [(name, SecretText.of(value).expose()) for name, value in request.headers]
    try:
        answered = http.request(request.method, url, headers=headers, content=request.body)
    except http.TimeoutException:
        raise Unanswered("timed_out") from None
    return Response(answered.status_code, list(answered.headers.items()), answered.content)


recorder = Recorder(client, naming=True)
token = SecretText(["Bearer ", Secret.named("API_TOKEN", read)])
recorder.send(Request("GET", "https://api.example/notes/7", [("authorization", token)]))
Path("tests/notes.cassette").write_text(recorder.cassette().written())
```

A URL and a header may be a `Secret` or a `SecretText`, and a credential is
handed over as one. `cassette()` hands over what was recorded with every
secret taken out, and refuses a recording that still holds one in any
spelling: `Refused`, whose `places` say where and whose message never says
what.

An `Unanswered` your client raises is recorded as the way the request went.
Anything else it raises comes out of `send`, and that request is left out.

`Scrub` adds to what is taken out: the redactor's `keys` and `shapes`,
secrets it is told of, a name written in place of an account, ids that are
renumbered, response headers that are kept, and the longest body. `scrubbed`
does the same to a cassette that was recorded elsewhere.

A recorder may be shared by threads. `send` calls your client on the thread
that asked, so an `asyncio` program sends with `asyncio.to_thread`.

`exchanges()` is what a cassette holds, as values. A request, a response and
a body are shown without a credential and by a body's length.

Every answer is the engine's, the answer of the Rust crate and the TypeScript
package to the cases of `vectors/cassette/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
