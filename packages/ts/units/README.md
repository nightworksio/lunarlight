# @nightworksio/lunarlight-units

Sizes in bytes, read and written in decimal and binary units, each by
its own symbol. It reads and writes them as the Rust crate
`lunarlight-units` does, and the shared vectors in `vectors/units` hold
both to that.

```ts
import { Places, read, write } from '@nightworksio/lunarlight-units';

write(1_500_000_000, 'decimal'); // '1.5 GB'
write(1_500_000_000, 'binary'); // '1.4 GiB'
write(1_050_000_000n, 'decimal', Places.of(3)); // '1.050 GB'
read('1.5 GiB'); // 1610612736n
read('10G', 'binary'); // 10737418240n
read('1.5 KB'); // throws UnitsError, ambiguous
```

A disk's label, a download limit and a quota are a number and a unit,
and two units go by near the same name: a copy that divides by 1024 and
still writes `GB` shows 1.5 GB as 1.4 GB. Here `kB`, `MB`, `GB`, `TB`,
`PB` and `EB` are steps of 1000, and `KiB`, `MiB`, `GiB`, `TiB`, `PiB`
and `EiB` steps of 1024, each a `Unit`.

- `write` and `Written.of` put a count in the largest unit of a
  `System` it fills, to `Places` from 0 to 3, one by default, bytes
  always whole, and a number that rounds up to a whole next unit in that
  unit: `1.0 MB`, never `1000.0 kB`. A half is rounded up, as
  `Intl.NumberFormat` rounds one. `Written` answers its `whole()`,
  `fraction()` and `unit()` for a caller that writes the number in a
  language's own way.
- `read` takes digits with at most one point between two of them and a
  symbol as it is written, or none for bytes, to the nearest byte, a
  half up. `KB`, `kb`, `Mb`, `kib` and any symbol in another case are
  refused as `ambiguous`; a bare `K`, `M` or `G` too, unless the `Bare`
  given says what the program read from means by one. A `UnitsError`
  says why by its `kind`, and holds nothing of the text.

A count of bytes is a `bigint`: a `number` holds no whole number past
2⁵³, and every step is worked in whole numbers, so no floating point
rounds a size another way. `write` takes a `number` that is a safe
integer as well. A size read is at most `MOST_BYTES`, 2⁶³ − 1, the
bound in every language.

Lengths of time and rates are read and written by the same rules, each
unit by one symbol: `ms`, `s`, `m`, `h`, `d` and `w`.

```ts
import { Rate, readDuration, writeDuration } from '@nightworksio/lunarlight-units';

readDuration('30m'); // 1800000, in milliseconds
writeDuration(5_400_000); // '90m', the largest unit that holds it whole
writeDuration(0); // '0s'
readDuration('30M'); // throws TimeError, ambiguous: a month to some programs
readDuration('5hh'); // throws TimeError, unit, whose meant is 'h'
Rate.read('120/m').exceeds(Rate.read('3/s')); // false
```

- `readDuration` takes a whole number and a symbol, with ASCII white
  space around both and between them, and answers milliseconds. A
  fraction (`1.5h`), a number with no unit, a symbol in another case
  and a length of more than `MOST_MILLISECONDS`, 2⁵³ − 1, are refused;
  a slip of a symbol is refused with the symbol it meant.
- `writeDuration` writes a whole number of milliseconds in the largest
  unit that holds it whole, so `readDuration` reads it back, and throws
  a `RangeError` for one below zero or past `MOST_MILLISECONDS`, as the
  crate's `time::write` answers nothing past it.
- `Rate.read` takes a count from 1 to 2³² − 1, a slash and a unit, and
  `toString` writes it as it was read, `120/m` and not `2/s`; `exceeds`
  says whether it allows more than another over any length of time.
- `readDecimalDuration` reads a number and the symbol of the unit it
  counts, as a service names a wait (`1.5` seconds, `2500.5`
  milliseconds), exactly as it is written in decimal and not through a
  double, to a `bigint` of nanoseconds; a part of a nanosecond is a
  whole one, so a wait is never shorter than it asks. It answers
  `undefined` for a text of more than `MOST_DECIMAL_BYTES` (128), one
  that is no number as JSON writes one (zeros before its digits
  allowed), one below nothing, or one past 2⁶⁴ seconds less a
  nanosecond.
- A `TimeError` says why by its `kind`, and holds nothing of the text.
