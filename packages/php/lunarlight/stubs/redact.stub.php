<?php

// The classes ext-lunarlight registers for `redact`, as PHP declares them, for an analysis and for
// an editor, under `Lunarlight\Redact\`. A plain value is a `readonly` property, which the
// extension serves by a getter; what may hold a credential is behind a method. It is never loaded:
// the extension defines these classes. The extension's `tests/StubTest.php` holds each class,
// property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Redact {
    use Countable;
    use InvalidArgumentException;
    use JsonSerializable;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use Lunarlight\Secret\Secret;
    use OverflowException;
    use RuntimeException;
    use SensitiveParameter;
    use Stringable;
    use TypeError;
    use ValueError;

    /** Why a value was not redacted: it holds more values than a redactor reads. */
    final class TooMany extends OverflowException implements Explain, Refusal
    {
        public const string KIND = 'too_many';

        public function __construct()
        {
        }

        /** What is wrong, in `snake_case`: the name it has in every language. */
        public function kind(): string
        {
        }

        /** This error, explained as the engine explains it, as the problem `code`. */
        public function explain(Code $code): Problem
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

    /** Why a redactor could not be made from the rules it was given. */
    final class InvalidRule extends InvalidArgumentException implements Explain, Refusal
    {
        /** `marker`, `pattern`, `known`, `marker_key` or `replacement`. */
        public readonly string $reason;

        private function __construct()
        {
        }

        public static function marker(string $marker): self
        {
        }

        public static function pattern(string $name, string $reason): self
        {
        }

        public static function known(): self
        {
        }

        public static function markerKey(): self
        {
        }

        public static function replacement(): self
        {
        }

        /** What is wrong, in `snake_case`: the name it has in every language. */
        public function kind(): string
        {
        }

        /** This error, explained as the engine explains it, as the problem `code`. */
        public function explain(Code $code): Problem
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

    /** Why a text is not {@see Checked}: the gate found a secret in it, and says neither which nor where. */
    final class Leak extends RuntimeException implements Explain, Refusal
    {
        public const string KIND = 'leak';

        public function __construct()
        {
        }

        /** What is wrong, in `snake_case`: the name it has in every language. */
        public function kind(): string
        {
        }

        /** This error, explained as the engine explains it, as the problem `code`. */
        public function explain(Code $code): Problem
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

    /** A text the gate found no secret in. Only a gate makes one. */
    final class Checked implements JsonSerializable, Stringable
    {
        public readonly string $text;

        private function __construct()
        {
        }

        public function __toString(): string
        {
        }

        public function jsonSerialize(): string
        {
        }
    }

    /** A sum the characters of a value hold to, asked of what a shape's pattern finds. */
    enum Checksum: string
    {
        case Iban = 'iban';
        case Bsn = 'bsn';
    }

    final class Keys
    {
        public static function none(): self
        {
        }

        public static function credentials(): self
        {
        }

        public static function privateContent(): self
        {
        }

        public static function settings(): self
        {
        }

        public function named(string ...$names): self
        {
        }

        public function holding(string ...$words): self
        {
        }

        public function ending(string ...$endings): self
        {
        }

        public function and(self $others): self
        {
        }

        public function holds(string $key): bool
        {
        }
    }

    final class Shape
    {
        public readonly string $name;

        /**
         * @param string|list<string>|null $proof a pattern, or several, each of which has to be found
         *                                        in what would be removed
         *
         * @throws InvalidRule where a pattern cannot be read
         * @throws TypeError   where a proof is no text
         */
        public function __construct(
            string $name,
            string $pattern,
            string|array|null $proof = null,
            ?string $checksum = null,
        ) {
        }

        public static function segmentAfter(string $name, string $prefix): self
        {
        }

        /** @return list<self> */
        public static function standard(): array
        {
        }
    }

    final class Report implements Countable, JsonSerializable
    {
        public function count(?string $rule = null): int
        {
        }

        /** @return array<string, int> */
        public function toArray(): array
        {
        }

        public function jsonSerialize(): object
        {
        }
    }

    /**
     * The rules a {@see Redactor} is made of, and a {@see Learned} beside what it learns. A dump shows
     * the marker and how many known values and values handed they hold, and none of those.
     */
    final class Rules
    {
        /**
         * @param ?list<Shape> $shapes
         * @param ?array<string|list<string>> $known a value under a key that is a number has no
         *                                           name, and a list of values is named by its key
         * @param ?list<string> $handed values shown to a person on purpose, each left where it
         *                              stands alone
         *
         * @throws TypeError where a shape, a known value or a value handed is none, or a value or
         *                   a name is not UTF-8
         */
        public function __construct(
            string $marker = '[REDACTED]',
            ?Keys $keys = null,
            ?array $shapes = null,
            #[SensitiveParameter]
            ?array $known = null,
            bool $namedKnown = false,
            ?Keys $references = null,
            #[SensitiveParameter]
            ?array $handed = null,
        ) {
        }

        /**
         * The same rules, each marker drawn from its value with `key`, as `[REDACTED:~1f0c9ae2]`, so
         * two places that held one secret can be told to be the same: `random_bytes(32)` for one
         * process, or a key the processes share. Without one a marker says nothing more, and no
         * guess can be tried. Whoever holds it can try them, and so can whoever has texts of their
         * own redacted with it and reads what comes out. A `Redactor` refuses a key shorter than 32
         * bytes, as an {@see InvalidRule}.
         */
        public function withMarkerKey(#[SensitiveParameter] string $key): self
        {
        }

        /**
         * The same rules, and each value of `known`, listed as the constructor takes them, replaced by
         * `replacement` in place of the marker, as written. A value listed without one too goes as
         * this says. A {@see Redactor} refuses a text it cannot write, as an {@see InvalidRule}.
         *
         * @param array<string|list<string>> $known
         *
         * @throws TypeError where a known value is none, or one or its name is not UTF-8
         */
        public function withKnownAs(string $replacement, #[SensitiveParameter] array $known): self
        {
        }

        /**
         * The same rules, looking for no known value of fewer characters than `shortest`: one letter
         * stands for every such letter of a text. Such a value is **shown** wherever it is written,
         * and {@see Redactor::leftOut()} names each.
         *
         * @throws ValueError where `shortest` is below 1
         */
        public function withShortestKnown(int $shortest): self
        {
        }

        /** @return array{marker: string, known: int, handed: int} */
        public function __debugInfo(): array
        {
        }
    }

    /** Removes credentials, by every rule it was made with at once. A dump shows its marker alone. */
    final class Redactor
    {
        public const int LONGEST_LINE = 65536;

        /**
         * A redactor of `rules`, or of everything that ships where they are left out.
         *
         * @throws InvalidRule where a rule cannot be made
         */
        public function __construct(?Rules $rules = null)
        {
        }

        public function text(#[SensitiveParameter] string $text, ?Report $report = null): string
        {
        }

        /** @return list<Secret> */
        public function taken(#[SensitiveParameter] string $text): array
        {
        }

        /**
         * Every secret the rules find in `text`, in the order they stand: what {@see self::taken()}
         * takes, told without a part of it. Bytes that are no text are read as U+FFFD, and a place
         * after them counts its three bytes.
         *
         * @return list<Sighting>
         */
        public function scan(#[SensitiveParameter] string $text): array
        {
        }

        public function value(#[SensitiveParameter] mixed $value, ?Report $report = null): mixed
        {
        }

        /**
         * The name of each known value this looks for nowhere, as it is shorter than
         * {@see Rules::withShortestKnown()} says: null for one without a name, and never a value.
         * Each is shown wherever it is written, so a caller that finds any here warns of it, or
         * refuses to go on.
         *
         * @return list<?string>
         */
        public function leftOut(): array
        {
        }

        /**
         * A stream, which answers as {@see text()} does wherever its input is cut, reading lines of up to
         * `longestLine` bytes whole.
         *
         * One answer differs. What still has something in it after eight readings goes with its whole
         * line, and beside a known value that spans lines a stream takes out the side it is on alone.
         */
        public function stream(int $longestLine = 65536): Stream
        {
        }

        /** @return array{marker: string} */
        public function __debugInfo(): array
        {
        }
    }

    final class Stream
    {
        public readonly Report $report;

        public function push(#[SensitiveParameter] string $piece): string
        {
        }

        public function finish(): string
        {
        }

        /** @return array{report: Report} */
        public function __debugInfo(): array
        {
        }
    }

    /**
     * A secret found in a text: the rule that found it and where it starts, and nothing of the
     * secret, neither a part of it nor how long it is. Only a {@see Redactor} makes one.
     */
    final class Sighting
    {
        /** The rule, as a {@see Report} names it: `known:SMTP_PASSWORD`, or `shape:jwt`. */
        public readonly string $rule;

        /** The byte of the text it starts at. */
        public readonly int $offset;

        /** The line that is on, from 1, as an editor counts lines. */
        public readonly int $line;

        private function __construct()
        {
        }
    }

    /**
     * What looks for known secrets. A dump shows how many it was handed, null for one a
     * {@see Learned} handed out, and none of them.
     */
    final class Gate
    {
        /**
         * @param list<Secret|string> $secrets
         *
         * @throws InvalidRule
         */
        public function __construct(#[SensitiveParameter] array $secrets)
        {
        }

        /** @return array{secrets: ?int} */
        public function __debugInfo(): array
        {
        }

        public function finds(#[SensitiveParameter] string $text): bool
        {
        }

        /** @throws Leak */
        public function check(#[SensitiveParameter] string $text): Checked
        {
        }

        /** @throws Leak */
        public function redacted(Redactor $redactor, #[SensitiveParameter] string $text): Checked
        {
        }
    }

    final class Alike
    {
        /** @param list<int> $hex */
        public function __construct(bool $uuids, array $hex, bool $moments)
        {
        }

        /**
         * Where `taken` first differs from `held`, or null where they are alike.
         *
         * @throws TypeError where a value is no JSON the engine reads
         */
        public function difference(
            #[SensitiveParameter]
            mixed $held,
            #[SensitiveParameter]
            mixed $taken,
        ): ?Difference {
        }
    }

    /**
     * Where two values first differ, as JSON Pointers (RFC 6901): the first into the values, and
     * where the difference is inside a text that holds JSON in both, the next into that document, and
     * so on. It says where and never what, so it is shown wherever the values cannot be: a key the
     * rules that ship would remove from a text is withheld in it. Only an {@see Alike} makes one.
     */
    final class Difference implements Stringable
    {
        /**
         * Each pointer, the first into the values and each next one into the document the text at the
         * one before holds.
         *
         * @var list<string>
         */
        public readonly array $pointers;

        /** Where in the values: the text that holds a document, where the difference is inside one. */
        public readonly string $pointer;

        private function __construct()
        {
        }

        /** Where they differ, in words: `the values differ at "/a", in the JSON it holds at "/b"`. */
        public function __toString(): string
        {
        }
    }

    /**
     * The form of a name a configuration gives a secret by, `SERVER_TOKEN`, which a redactor leaves
     * as a reference: words of capitals, each with digits after it or none, or of digits alone,
     * joined by `_`, beginning with a capital.
     */
    final class Reference
    {
        /** The longest name, in bytes: the longest a marker shows, as `[REDACTED:NAME]`. */
        public const int MOST_BYTES = 64;

        /** The longest word of a name, in bytes: a Base32 secret of 80 bits is one longer. */
        public const int MOST_WORD_BYTES = 15;

        /** Whether `$name` is plainly the name of a secret and no secret. Bytes not UTF-8 are none. */
        public static function is(string $name): bool
        {
        }
    }

    final class Spelling
    {
        public static function of(string $spelling, #[SensitiveParameter] string $value): string
        {
        }

        /** @return list<string> */
        public static function spellings(#[SensitiveParameter] string $value, bool $eitherCase): array
        {
        }
    }
}
