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
    use Lunarlight\Secret\Secret;
    use OverflowException;
    use RuntimeException;
    use SensitiveParameter;
    use Stringable;
    use TypeError;

    /** Why a value was not redacted: it holds more values than a redactor reads. */
    final class TooMany extends OverflowException
    {
        public const string KIND = 'too_many';

        public function __construct() {}
    }

    /** Why a redactor could not be made from the rules it was given. */
    final class InvalidRule extends InvalidArgumentException
    {
        /** `marker`, `pattern` or `known`. */
        public readonly string $kind;

        private function __construct() {}

        public static function marker(string $marker): self {}

        public static function pattern(string $name, string $reason): self {}

        public static function known(): self {}
    }

    /** Why a text is not {@see Checked}: the gate found a secret in it, and says neither which nor where. */
    final class Leak extends RuntimeException
    {
        public const string KIND = 'leak';

        public function __construct() {}
    }

    /** A text the gate found no secret in. Only a gate makes one. */
    final class Checked implements JsonSerializable, Stringable
    {
        public readonly string $text;

        private function __construct() {}

        public function __toString(): string {}

        public function jsonSerialize(): string {}
    }

    /** A sum the characters of a value hold to, asked of what a shape's pattern finds. */
    enum Checksum: string
    {
        case Iban = 'iban';
        case Bsn = 'bsn';
    }

    final class Keys
    {
        public static function none(): self {}

        public static function credentials(): self {}

        public static function privateContent(): self {}

        public static function settings(): self {}

        public function named(string ...$names): self {}

        public function holding(string ...$words): self {}

        public function ending(string ...$endings): self {}

        public function and(self $others): self {}
    }

    final class Shape
    {
        public readonly string $name;

        public function __construct(
            string $name,
            string $pattern,
            ?string $proof = null,
            ?string $checksum = null,
        ) {}

        public static function segmentAfter(string $name, string $prefix): self {}

        /** @return list<self> */
        public static function standard(): array {}
    }

    final class Report implements Countable, JsonSerializable
    {
        public function count(?string $rule = null): int {}

        /** @return array<string, int> */
        public function toArray(): array {}

        public function jsonSerialize(): object {}
    }

    /** Removes credentials, by every rule it was made with at once. A dump shows its marker alone. */
    final class Redactor
    {
        public const int LONGEST_LINE = 65536;

        /**
         * @param ?list<Shape> $shapes
         * @param ?array<string|list<string>> $known a value under a key that is a number has no
         *                                           name, and a list of values is named by its key
         * @param ?list<string> $handed values shown to a person on purpose, each left where it
         *                              stands alone
         */
        public function __construct(
            string $marker = '[REDACTED]',
            ?Keys $keys = null,
            ?array $shapes = null,
            #[SensitiveParameter]
            ?array $known = null,
            bool $named_known = false,
            ?Keys $references = null,
            #[SensitiveParameter]
            ?array $handed = null,
        ) {}

        public function text(#[SensitiveParameter] string $text, ?Report $report = null): string {}

        /** @return list<Secret> */
        public function taken(#[SensitiveParameter] string $text): array {}

        public function value(#[SensitiveParameter] mixed $value, ?Report $report = null): mixed {}

        public function stream(int $longest_line = 65536): Stream {}

        /** @return array{marker: string} */
        public function __debugInfo(): array {}
    }

    final class Stream
    {
        public readonly Report $report;

        public function push(#[SensitiveParameter] string $piece): string {}

        public function finish(): string {}

        /** @return array{report: Report} */
        public function __debugInfo(): array {}
    }

    /** What looks for known secrets. A dump shows how many it looks for, and none of them. */
    final class Gate
    {
        /**
         * @param list<Secret|string> $secrets
         *
         * @throws InvalidRule
         */
        public function __construct(#[SensitiveParameter] array $secrets) {}

        /** @return array{secrets: int} */
        public function __debugInfo(): array {}

        public function finds(#[SensitiveParameter] string $text): bool {}

        /** @throws Leak */
        public function check(#[SensitiveParameter] string $text): Checked {}

        /** @throws Leak */
        public function redacted(Redactor $redactor, #[SensitiveParameter] string $text): Checked {}
    }

    final class Alike
    {
        /** @param list<int> $hex */
        public function __construct(bool $uuids, array $hex, bool $moments) {}

        /**
         * @return ?list<string>
         *
         * @throws TypeError where a value is no JSON the engine reads
         */
        public function difference(#[SensitiveParameter] mixed $held, #[SensitiveParameter] mixed $taken): ?array {}
    }

    final class Spelling
    {
        public static function of(string $spelling, #[SensitiveParameter] string $value): string {}

        /** @return list<string> */
        public static function spellings(#[SensitiveParameter] string $value, bool $either_case): array {}
    }
}
