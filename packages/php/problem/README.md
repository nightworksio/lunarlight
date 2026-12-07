# nightworksio/lunarlight-problem

A problem that says what happened, what it means and what to do, as
`application/problem+json` (RFC 9457), with codes a project declares once
and publishes in an error index. It writes what the Rust crate
`lunarlight-problem` writes. PHP 8.4, `nightworksio/lunarlight-secret` and
`nightworksio/lunarlight-backoff`.

```php
use Lunarlight\Problem\Code;
use Lunarlight\Problem\Problem;

$code = Code::declare(
    'https://acme.example/errors',
    'ACME_E0001',
    409,
    'The order is already paid',
    'An order is paid once. A second payment is refused.',
);

$problem = new Problem(
    $code,
    'Order 1042 is already paid.',
    'Nothing was charged.',
    'Open the order to see its payment.',
)->withDetail($exception->getMessage()); // credentials in it are withheld

http_response_code($problem->status());
header('Content-Type: application/problem+json');
echo json_encode($problem);
```

- A `Problem` cannot be made without its three sentences. Its technical
  detail is for whoever runs the service, and is not in the document.
- A `Code` is stable: its `type` is its place in the project's error
  index. `Index::of` lists a project's codes, `Index::read` reads the JSON
  an index is committed as, whichever language wrote it, and
  `Index::after` refuses an index that removes a published code or gives
  one to another problem.
- A code is declared with how much it matters (a `Severity`, an error
  unless it says otherwise) and with what a process that ends on it exits
  with (1 unless it says otherwise, and from 1 to 125). A problem reads
  both from its code, and its document says its `severity`.
- `withRetryAfter` says when asking again may succeed, in whole seconds
  rounded up, for a `Retry-After` header, and `causedBy` names the problem
  that led to this one, which the document holds as a document of its own.
- `Repeated::folded` folds problems with the same code and the same account
  of what happened into the first of them, and keeps the count.
- `Explain` is for an error that turns into a problem under a code its
  caller chooses.
- `Withholder` takes credentials out of words another service wrote, a
  settings line or a URL among them, before an operator is shown them.
- `Retry` says how often to try and how long to wait, and words a failure
  that survived its tries. Its waits are a `Backoff` of
  `nightworksio/lunarlight-backoff`: 200 ms where none is given, doubled for
  each retry after the first, so the default three tries wait 200 ms and
  then 400 ms, and spread by a draw where the backoff is jittered. Nothing
  here waits. It answers as the Rust crate's `Retry` does, held to
  `vectors/problem/retry/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
