# nightworksio/lunarlight-backoff

How long to wait before trying again, how a wait is spread at random,
and when to stop asking a service that keeps failing.
A client that tries again at once makes a failure worse, and clients that
failed together try again together; waiting longer each time and moving
each wait by a random share answers both. It works each wait out as the
Rust crate `lunarlight-backoff` does, and the shared vectors in
`vectors/backoff` hold both to that. PHP 8.4, and nothing else.

```php
use Lunarlight\Backoff\Backoff;
use Lunarlight\Backoff\Jitter;

$drawn = unpack('n', random_bytes(2))[1];

$wait = Backoff::standard()->wait($failures, $drawn);
usleep($wait * 1000);

$spread = Jitter::tenth()->spread(4000, $drawn);
```

- `Backoff` is a wait that doubles from its `first` to its `longest`, in
  milliseconds: `standard()` waits a second at first and a minute at most.
  Where it is jittered, each wait falls between half of it and all of it.
- `Jitter` moves a wait by a share of it either way, a tenth with
  `tenth()`, for a wait the client chose rather than one a service named.
- A draw is the caller's: two random bytes read as a big-endian number,
  from whatever source it has, so the rule needs none of its own. Where
  none can be made, `wait` is given null and does not move the wait.
  `Draw::share()` is the part of a wait a draw is.

`Breaker` is a circuit breaker: after a `Trip`'s failures in a row it
opens and refuses every request for a pause, the `Trip`'s `Backoff`
waits, and once a pause is over it lets one request at a time through as
a trial. It is a value that never changes and reads no clock: each call is
handed the time in milliseconds since 1970 and answers the breaker after
it, and `toArray()` and `fromArray()` keep it as the same JSON the Rust
crate and the TypeScript package keep, so processes that share no memory
keep one breaker in a store, written back only where the store still
holds what was read.

```php
use Lunarlight\Backoff\Breaker;
use Lunarlight\Backoff\Outcome;
use Lunarlight\Backoff\Trip;

$trip = Trip::standard();
$admission = Breaker::fromArray($stored)->admit($trip, $nowMs);
if (!$admission->admitted()) {
    // Refused until $admission->until, without asking.
}
$breaker = $admission->breaker->settle($trip, $admission, Outcome::failedAbout($site), $laterMs, $drawn);
```

- Every answer short of a failure or a rate limit closes it. A failure
  about the target counted last is not counted again, a refusal for a
  rate limit opens it at once, and a request never sent says nothing.
  What is which is the caller's to say, who knows the service.
- A kept breaker that is not one is an `UnreadableBreaker`, of kind
  `unreadable`.

Every wait is worked out in whole milliseconds from a draw of 16 bits, so
the same draw gives the same wait in every language. A wait is at most
2^53 − 1 milliseconds, the most a TypeScript number holds exactly; one
longer, a negative one, or a draw outside 16 bits is a `ValueError`. This
package is PHP alone: its arithmetic is a few lines, which crossing into an
extension would cost more than.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
