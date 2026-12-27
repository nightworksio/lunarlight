# lunarlight-problem

A problem as its RFC 9457 document, problems said once with how often they
came, and how often to try again, with the engine of the Rust crate
`lunarlight-problem`, reached through `lunarlight-native`.

```python
from lunarlight.problem import Declared, Problem, Retry, document

SHIPPED = Declared(
    "ACME_E0001",
    409,
    "The order has already shipped",
    "Return it instead.",
    "https://acme.example/errors",
)

written = document(
    Problem(
        declared=SHIPPED,
        what="Order 7 shipped.",
        means="It can no longer change.",
        todo="Return it.",
    )
)
written.document  # the body of an application/problem+json answer
written.exit  # the exit code of a process that ends on it
```

Declare each code once, as a constant: the engine keeps every declaration for
as long as the process runs. `explained(declared)` answers whether one
explains its code, for a test over your registry. A problem whose code does
not is refused with a `ValueError`.

A `Problem` may also say where it stands (`state`), where what to do is done
(`todo_at`), what else there is to do (`remedies`), what each step of the
work it ended came to (`steps`), when to try again (`retry_after`) and the
problem it came of (`cause`). The document's `remedies` start with what to do
itself.

Its `detail` is for whoever runs the service and is in no document. With
`marking_detail` the document says that there is one.

`members` are RFC 9457's extension members, each a name and the text of one
JSON value. One a document does not take raises `MemberError`, whose `kind`
every language shares.

A `Problem` prints as its code, whether it has a detail and the names of its
members: `Problem(ACME_E0001, detail, members=[trace_id])`. No text you put in
is in the `repr` of it or of what is made of it, as it may hold a credential.

`folded(problems)` says each once, with how often it came.

```python
import secrets
from datetime import timedelta

from lunarlight.problem import Backoff

retry = Retry(5, Backoff(first=timedelta(seconds=1), longest=timedelta(minutes=1), jitter=True))
wait, said = retry.after(1, secrets.randbits(16))  # wait is None where it is given up
```

Every answer is the engine's, the answer of the Rust crate and every other
language to the cases of `vectors/problem/`. This package takes texts, so it
passes over `told/`, whose problems are made of messages.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
