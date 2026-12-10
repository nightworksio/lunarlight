# nightworksio/lunarlight-units

Sizes in bytes, read and written in decimal and binary units, each by
its own symbol. It reads and writes them as the Rust crate
`lunarlight-units` does, and the shared vectors in `vectors/units` hold
both to that. PHP 8.4, and no other package.

```php
use Lunarlight\Units\Bare;
use Lunarlight\Units\Places;
use Lunarlight\Units\Size;
use Lunarlight\Units\System;

Size::write(1_500_000_000, System::Decimal);                 // '1.5 GB'
Size::write(1_500_000_000, System::Binary);                  // '1.4 GiB'
Size::write(1_050_000_000, System::Decimal, Places::of(3));  // '1.050 GB'
Size::read('1.5 GiB');                                       // 1610612736
Size::read('10G', Bare::Binary);                             // 10737418240
Size::read('1.5 KB');                                        // throws UnitsError, ambiguous
```

A disk's label, a download limit and a quota are a number and a unit,
and two units go by near the same name: a copy that divides by 1024 and
still writes `GB` shows 1.5 GB as 1.4 GB. Here `kB`, `MB`, `GB`, `TB`,
`PB` and `EB` are steps of 1000, and `KiB`, `MiB`, `GiB`, `TiB`, `PiB`
and `EiB` steps of 1024, each a case of `Unit`.

- `Size::write` and `Written::of` put a count in the largest unit of a
  `System` it fills, to `Places` from 0 to 3, one by default, bytes
  always whole, and a number that rounds up to a whole next unit in that
  unit: `1.0 MB`, never `1000.0 kB`. A half is rounded up. `Written`
  answers its `whole()`, `fraction()` and `unit()` for a caller that
  writes a number in a language's own way.
- `Size::read` takes digits with at most one point between two of them
  and a symbol as it is written, or none for bytes, to the nearest byte,
  a half up. `KB`, `kb`, `Mb`, `kib` and any symbol in another case are
  refused as `ambiguous`; a bare `K`, `M` or `G` too, unless `Bare` says
  what the program read from means by one. A `UnitsError` says why by
  its `Reason`, and holds nothing of the text.

Every step is worked in whole numbers, never in floating point, into
which PHP turns an integer that overflows, so a size is rounded as the
Rust crate rounds it. A size is at most `Size::MOST_BYTES`, PHP's own
largest integer, which is the bound in every language.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
