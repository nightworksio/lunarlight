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

return respond(problem); // 409, application/problem+json
```

## Codes

`codes` declares a project's codes once, with everything published about
each. A retired code has no constant, so nothing can raise it, and it stays in
`CODES`, the list an error index is made from. Where the Rust macro refuses to
compile a code that explains nothing (a code that cannot be written in a URL,
a status outside 400 to 599, a blank title or docs), `codes` throws a
`TypeError` when it is called, and so it does for a code declared twice and
for a constant named `CODES`.

The error index itself, the page and the JSON file that hold a project to the
codes it published, is made by `lunarlight-problem-index` from the Rust
registry, and is not part of this package.

## Detail

A problem's detail is passed through `withheld` line by line, so a credential
a service echoes back never reaches it, and the document leaves the detail
out: it is for whoever runs the service. `withheld`, `withheldBy`,
`withoutQuery`, `withoutCredentials` and `Withholder` are the rules of the
Rust crate `lunarlight-secret`, and a test holds them to its answers for every
text its own tests are written with and some three thousand more lines.

White space is what Unicode and Rust call white space, which is not what
`String.prototype.trim` takes away: a line is split and trimmed as the Rust
crate splits and trims it.

## Attempts and plurals

`stillFailing(attempts)` words a failure that was still there after it was
tried again the same way everywhere, and says nothing of one tried once. How
often to try and how long to wait is not decided here: whoever tried hands
over the number of attempts. `s(count)` is the plural suffix of a count.

## Tests

`test/rust/expected.json` holds the digest of what the Rust crate makes of
each line of `test/rust/inputs.ts`, ten to a line, and the tests hold this
package to it, in Node and inside workerd. Where the inputs or the Rust rules change, write it
again with `node problem/test/rust/expect.ts` from `packages/ts`, which builds
the program in `test/rust/probe` with cargo.
