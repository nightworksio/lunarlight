# @nightworksio/lunarlight-problem

A problem that says what happened, what it means and what to do about it,
answered as an RFC 9457 problem document. It answers as the Rust crate
`lunarlight-problem` does, and runs in Node, in a browser and in a Cloudflare
Worker.

```ts
import { Problem, codes, respond } from '@nightworksio/lunarlight-problem';

const errors = codes('https://acme.example/errors', {
    ACME_E0001: {
        status: 409,
        title: 'The order has already shipped',
        docs: 'An order can be changed until it ships. Return it instead.',
    },
    ACME_E0002: {
        status: 503,
        title: 'The warehouse is closed',
        docs: 'It opens at eight.',
        retired: '2.0',
    },
});

const problem = new Problem(
    errors.ACME_E0001,
    'Order 7 shipped this morning.',
    'It can no longer be changed.',
    'Return it when it arrives.',
).withDetail(carrierSaid);

const response = respond(problem); // 409, application/problem+json
```

## Codes

`codes` declares a project's codes once, with everything published about
each. A retired code has no constant, so nothing can raise it, and it stays in
`CODES`, the list an error index is made from.

Where the Rust macro refuses to compile a code that explains nothing (a code
that cannot be written in a URL, a status outside 400 to 599, a blank title or
docs), `codes` throws a `TypeError` when it is called, and so it does for a
code declared twice and for a constant named `CODES`.

A code is an `error` and ends a process with `FAILURE`, 1, unless it names
its `severity` (`advisory`, `warning`, `error` or `critical`) and its `exit`.
An exit code is from 1 to 125, as `exitsWith` says: zero is success, and a
shell answers the numbers above for a command it could not run or one a signal
ended. A problem reads both from its code, as `problem.severity` and
`problem.exit`, so it cannot disagree with what is published.

The error index itself, the page and the JSON file that hold a project to the
codes it published, is made by `lunarlight-problem-index` from the Rust
registry, and is not part of this package.

## Detail

A problem's detail is passed through `withheld` line by line, so a credential
a service echoes back never reaches it, and the document leaves the detail
out: it is for whoever runs the service.

`withheld`, `withheldBy`, `withoutQuery`, `withoutCredentials` and
`Withholder` are re-exported from `@nightworksio/lunarlight-secret`, as the
Rust crate re-exports them, and a test here holds them to the Rust crate's
answers for every text its own tests are written with and some three
thousand more lines.

White space is what Unicode and Rust call white space, which is not what
`String.prototype.trim` takes away: a line is split and trimmed as the Rust
crate splits and trims it.

## In another language

`Problem.saying(code, what, means, todo)` takes three sentences of
`@nightworksio/lunarlight-said` in place of three texts. The document holds
their English, and in its member `message` what each says in no language: an
id with its arguments, by the names `detail`, `means` and `todo`.
Whoever shows the problem in another language finds the sentence by them.

`translated(say)` is the problem with each of the three as `say` puts it into
the reader's language, or `undefined` where it has not all of them.

A sentence has no private argument, since the document writes its English
whole. A message that is none throws, and belongs in `withDetail`.

## Extension members

`withMember(name, value)` adds an extension member of RFC 9457 to the
document: a name and one JSON value, as text. `document()` writes the text
as it was given, after the document's own members.

A name is an ASCII letter and then letters, digits and `_`, and none the
document writes itself. A `MemberError` names why a member is refused, by
the same `kind` as the Rust crate.

A member is no property of the problem: an inspector and `toString` show
none. It leaves in the document and through `members`.

## More than one thing to do

`orTry(new Remedy(action, place))` adds what to try where `todo` did not help,
and `todoAt(place)` says where `todo` is done. `inState(state)` says where the
problem stands, and `withSteps(steps)` what each `Step` of the work it ended
came to. An action and a step's name are each a text or a sentence.

`markingDetail()` has the document say `detail_withheld` where there is a
detail, for a caller who may ask for it. The document holds `state`,
`remedies`, `steps` and `detail_withheld` only where there is something to
say.

A code declared with `means` says in one sentence what every problem with it
means: `code.means`, which is its docs where it has none.

## A form of your own

`respond(problem, headers, wire)` writes the problem in the form `wire`, an
object with a `media` type and a `document(problem)`. It is `RFC_9457`, the
problem document, unless you hand it another.

## A wait, a cause, and the same problem many times

`withRetryAfter(milliseconds)` says when asking again may succeed. It is kept
in whole seconds, rounded up, as a `Retry-After` header says it, and `respond`
sends that header. Trying again is not decided here: the wait is a value and
nothing more.

`causedBy(problem)` names the problem that led to this one, which is also the
error's `cause`. The document has `severity`, and `retry_after` and `cause`
only where there is one. `problem.document()` writes it as text, as `respond`
sends it and as the Rust crate's `Problem::document` writes it.

`folded(problems)` says each problem once, in the order it first came, with
how many `times` it came and `said()`, the sentence for that, or nothing where
it came once. The same is the same code and the same account of what
happened: one code about two things is two problems.

## Attempts and plurals

`stillFailing(attempts)` words a failure that was still there after it was
tried again the same way everywhere, and says nothing of one tried once.

`Retry` says how often to try and how long to wait in between. Its waits are
a `Backoff` of `@nightworksio/lunarlight-backoff`: 200 ms where none is
given, doubled for each retry after the first, so the default three tries
wait 200 ms and then 400 ms, and spread by a draw where the backoff is
jittered. It answers as the Rust crate's `Retry` does. Nothing here waits.

`s(count)` is the plural suffix of a count.

## Tests

`vectors/problem/` holds the documents, the folding, which declarations
explain a code, and what a `Retry` waits and says, and `pnpm vectors` runs
them.

What the withholder this package re-exports makes of a line is held by
`vectors/secret/withheld/`, which the secret package answers.
