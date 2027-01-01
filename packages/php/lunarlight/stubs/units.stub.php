<?php

// The classes ext-lunarlight registers for `units`, as PHP declares them, for an analysis and for
// an editor, under `Lunarlight\Units\`. A plain value is a `readonly` property, which the extension
// serves by a getter. It is never loaded: the extension defines these classes. The extension's
// `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Units {
    use Lunarlight\Problem\Refusal;
    use RuntimeException;
    use SensitiveParameter;
    use Stringable;
    use ValueError;

    /** Why a text is not a size, by the name it has in every language. */
    enum Reason: string
    {
        case Empty = 'empty';
        case TooLong = 'too_long';
        case Number = 'number';
        case Places = 'places';
        case PartialByte = 'partial_byte';
        case Unit = 'unit';
        case Ambiguous = 'ambiguous';
        case TooLarge = 'too_large';

        /** What the reason means, in the crate's words. */
        public function says(): string
        {
        }
    }

    /**
     * Why a text is not a size: the kind of fault, and the unit a slip of one most likely meant. It
     * holds nothing of the text, so it may be printed wherever the text may not. Only the extension
     * makes one.
     */
    final class UnitsError extends RuntimeException implements Refusal
    {
        /** What is wrong. */
        public readonly Reason $reason;

        /**
         * Where a unit there is not is a slip of a symbol, as `MBB` is of `MB`, the unit of that
         * symbol: one of the units' own, so the error still holds nothing of the text.
         */
        public readonly ?Unit $meant;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): Reason
        {
        }

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        /**
         * What follows the words of {@see Reason::Unit} where it names the symbol the unit most likely
         * meant, in the crate's words.
         */
        public static function meantSays(string $meant): string
        {
        }

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
        {
        }
    }

    /** A system of units, by the name it has in every language: steps of 1000 or of 1024. */
    enum System: string
    {
        /** `kB`, `MB`, `GB`, `TB`, `PB` and `EB`: steps of 1000. */
        case Decimal = 'decimal';

        /** `KiB`, `MiB`, `GiB`, `TiB`, `PiB` and `EiB`: steps of 1024. */
        case Binary = 'binary';

        /** How many of a unit the next one is: 1000 or 1024. */
        public function step(): int
        {
        }

        /**
         * Its units, bytes first.
         *
         * @return list<Unit>
         */
        public function units(): array
        {
        }
    }

    /** A unit of bytes, with one size and one symbol, its value. */
    enum Unit: string
    {
        case Byte = 'B';
        case Kilobyte = 'kB';
        case Megabyte = 'MB';
        case Gigabyte = 'GB';
        case Terabyte = 'TB';
        case Petabyte = 'PB';
        case Exabyte = 'EB';
        case Kibibyte = 'KiB';
        case Mebibyte = 'MiB';
        case Gibibyte = 'GiB';
        case Tebibyte = 'TiB';
        case Pebibyte = 'PiB';
        case Exbibyte = 'EiB';

        /** How many bytes one of it is. */
        public function bytes(): int
        {
        }
    }

    /**
     * What a bare letter, `K`, `M`, `G`, `T`, `P` or `E` in either case, means where a size is
     * written with one, by the name it has in every language. A download client writes `10G` for
     * 1024³ bytes and a disk tool for 1000³, and nothing in the letter says which.
     */
    enum Bare: string
    {
        /** A bare letter is refused as {@see Reason::Ambiguous}. */
        case Refused = 'refused';

        /** A bare letter is the decimal unit: `G` is `GB`. */
        case Decimal = 'decimal';

        /** A bare letter is the binary unit: `G` is `GiB`. */
        case Binary = 'binary';
    }

    /**
     * Sizes in bytes, read and written as the crate reads and writes them: each unit has one size
     * and one symbol, so a figure means one count whoever reads it. Every step is in whole numbers,
     * so a size is rounded the same in every language.
     */
    final class Size
    {
        /** The most bytes a size is written in, held to before it is read. */
        public const int MOST_TEXT_BYTES = 64;

        /**
         * The most digits after the point, once the zeros at their end are left off: an exbibyte is
         * 1024⁶ bytes, so 18 places tell every byte of it apart.
         */
        public const int MOST_FRACTION_DIGITS = 18;

        /** The most bytes a size is: the most a signed count of 64 bits holds, which is PHP's integer. */
        public const int MOST_BYTES = PHP_INT_MAX;

        /**
         * `bytes` in the largest unit of `system` it fills, to `places` places (one where none is
         * given), rounded to the nearest, a half up: `1.5 GB`, `1.4 GiB`, `512 B`.
         *
         * @throws ValueError where `bytes` is below zero
         */
        public static function write(int $bytes, System $system, ?Places $places = null): string
        {
        }

        /**
         * The count of bytes `text` writes, to the nearest byte: a number and a unit's symbol,
         * `1.5 GB`, `512 KiB` or `4096`. A spelling that could mean another size is refused, `KB`,
         * `kb`, `Mb`, `kib`, and a bare `G` unless `bare` ({@see Bare::Refused} where none is given)
         * says what the program it was read from means by one.
         *
         * @throws UnitsError that says why the text is no size
         */
        public static function read(#[SensitiveParameter] string $text, ?Bare $bare = null): int
        {
        }
    }

    /**
     * How many places after the point a size is written with, from 0 to {@see Places::MOST}. Only
     * the extension makes one.
     */
    final class Places
    {
        /**
         * The most places: each decimal unit is a thousand of the one below it, so a fourth place
         * says what the next unit down says better.
         */
        public const int MOST = 3;

        /** How many places. */
        public readonly int $count;

        private function __construct()
        {
        }

        /** One place: enough to tell 1.4 GB from 1.5 GB. */
        public static function one(): self
        {
        }

        /** `places` places, or null where it is not from 0 to {@see Places::MOST}. */
        public static function of(int $places): ?self
        {
        }
    }

    /**
     * A count of bytes rounded into the unit it is written in: the number and the unit. Written as a
     * text it is `1.5 GB`; a caller that writes a number the way a language does takes its whole
     * number, its fraction and its unit and writes them itself. Only the extension makes one.
     */
    final class Written implements Stringable
    {
        /** The unit it is written in. */
        public readonly Unit $unit;

        /** How many places it is written with: none for bytes, and as many as asked for otherwise. */
        public readonly int $places;

        /** The number before the point. */
        public readonly int $whole;

        /** The places after the point, as one number: 5 for `1.5 GB`, and 50 for `1.050 GB`. */
        public readonly int $fraction;

        private function __construct()
        {
        }

        /**
         * `bytes` in the largest unit of `system` it fills at least one of, rounded to `places`
         * places (one where none is given), a half up. Bytes are written whole, and a number that
         * rounds up to a whole next unit is written in that unit: 999,999 bytes are `1.0 MB`.
         *
         * @throws ValueError where `bytes` is below zero
         */
        public static function of(int $bytes, System $system, ?Places $places = null): self
        {
        }

        /** The number with a point and its places, a space and the unit's symbol: `1.5 GB`. */
        public function __toString(): string
        {
        }
    }

    /** Why a text is not a length of time or a rate, by the name it has in every language. */
    enum TimeReason: string
    {
        case Empty = 'empty';
        case TooLong = 'too_long';
        case Number = 'number';
        case Unit = 'unit';
        case Ambiguous = 'ambiguous';
        case TooLarge = 'too_large';
        case Rate = 'rate';
        case Zero = 'zero';
        case TooMany = 'too_many';

        /** What the reason means, in the crate's words. */
        public function says(): string
        {
        }
    }

    /**
     * Why a text is not a length of time or a rate: the kind of fault, and the unit a slip of one
     * most likely meant. It holds nothing of the text, so it may be printed wherever the text may
     * not. Only the extension makes one.
     */
    final class TimeError extends RuntimeException implements Refusal
    {
        /** What is wrong. */
        public readonly TimeReason $reason;

        /**
         * Where a unit there is not is a slip of a symbol, as `hh` is of `h`, the unit of that symbol:
         * one of the units' own, so the error still holds nothing of the text.
         */
        public readonly ?TimeUnit $meant;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): TimeReason
        {
        }

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
        {
        }
    }

    /**
     * A unit of time, with one length and one symbol, its value. A month and a year have no one
     * length, so neither is a unit.
     */
    enum TimeUnit: string
    {
        /** A millisecond. */
        case Millisecond = 'ms';

        /** A second. */
        case Second = 's';

        /** A minute. Only the small letter: `M` is a month to some programs. */
        case Minute = 'm';

        /** An hour. */
        case Hour = 'h';

        /** A day of 24 hours. */
        case Day = 'd';

        /** A week of 7 days. */
        case Week = 'w';

        /** How many milliseconds one of it is. */
        public function milliseconds(): int
        {
        }
    }

    /**
     * Lengths of time in words, read and written as the crate reads and writes them: a whole number
     * and one symbol a unit, `30m`, and none in another case, since `M` is a month to some programs.
     * A length is a count of whole milliseconds, at most {@see Duration::MOST_MILLISECONDS}, which
     * every language holds.
     */
    final class Duration
    {
        /** The most milliseconds a length of time is: 2⁵³ − 1, about 285,000 years. */
        public const int MOST_MILLISECONDS = 9_007_199_254_740_991;

        /**
         * The longest text `decimal()` reads, in bytes: a number a service names a wait with is a few
         * dozen at most.
         */
        public const int MOST_DECIMAL_BYTES = 128;

        /**
         * The milliseconds `text` writes: a whole number and a unit's symbol, `30m` or `30 m`, ASCII
         * white space allowed around both and between them.
         *
         * @throws TimeError that says why the text is no length of time
         */
        public static function read(#[SensitiveParameter] string $text): int
        {
        }

        /**
         * `milliseconds` in the largest unit that holds it whole, `90m` and not `1.5h`, so that
         * {@see Duration::read()} reads it back as it was: none at all is `0s`.
         *
         * @throws ValueError where it is below zero or past {@see Duration::MOST_MILLISECONDS}, which
         *                    `read()` refuses and no language writes
         */
        public static function write(int $milliseconds): string
        {
        }

        /**
         * The nanoseconds `number` counts in `unit`, read exactly as it is written in decimal, a
         * fraction and an exponent among it, as JSON writes a number, and a part of a nanosecond
         * taken as a whole one: a wait a service names, `1.5` seconds or `2500.5` milliseconds. They
         * are a decimal text, as more than PHP's integer holds may be asked for, or null for a text
         * of more than {@see Duration::MOST_DECIMAL_BYTES}, one that is no such number, one below
         * nothing, or one past 2⁶⁴ seconds.
         *
         * @return numeric-string|null
         */
        public static function decimal(#[SensitiveParameter] string $number, TimeUnit $unit): ?string
        {
        }
    }

    /**
     * How many of something are allowed in a length of time: `120/m` is 120 in each minute. It is
     * written as it was read, `120/m` and not `2/s`: the unit says the window it is counted over.
     * Only the extension makes one.
     */
    final class Rate implements Stringable
    {
        /** How many, at least one. */
        public readonly int $count;

        /** In how long. */
        public readonly TimeUnit $per;

        private function __construct()
        {
        }

        /**
         * The rate `text` writes: a whole count, a slash and a unit, ASCII white space allowed around
         * each.
         *
         * @throws TimeError that says why the text is no rate
         */
        public static function read(#[SensitiveParameter] string $text): self
        {
        }

        /** Whether it allows more than `other` over any length of time: `3/s` exceeds `120/m`. */
        public function exceeds(Rate $other): bool
        {
        }

        /** The count, a slash and the unit: `120/m`. */
        public function __toString(): string
        {
        }
    }
}
