# nightworksio/lunarlight-backoff

How long to wait before trying again, and how a wait is spread at random.
A client that tries again at once makes a failure worse, and clients that
failed together try again together; waiting longer each time and moving
each wait by a random share answers both. It works each wait out as the
Rust crate `lunarlight-backoff` does, and the shared vectors in
`vectors/backoff` hold both to that. PHP 8.4, and nothing else.

```php
use Lunarlight\Backoff\Backoff;
use Lunarlight\Backoff\Draw;
use Lunarlight\Backoff\Jitter;

$wait = Backoff::standard()->wait($failures, Draw::of());
usleep($wait * 1000);

$spread = Jitter::tenth()->spread(4000, Draw::of() ?? 32_768);
```

- `Backoff` is a wait that doubles from its `first` to its `longest`, in
  milliseconds: `standard()` waits a second at first and a minute at most.
  Where it is jittered, each wait falls between half of it and all of it.
- `Jitter` moves a wait by a share of it either way, a tenth with
  `tenth()`, for a wait the client chose rather than one a service named.
- `Draw::of()` is two random bytes read as a big-endian number, the draw
  every spread is worked out from, from the host's own source or a
  `Randomizer` given, and null where none can be made: a wait is then not
  moved. `Draw::share()` is the part of a wait a draw is.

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
