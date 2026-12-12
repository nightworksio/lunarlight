<?php

// The classes ext-lunarlight registers for `messageformat`, as PHP declares them, for an analysis
// and for an editor: its classes under `Lunarlight\Native\MessageFormat\`. A plain value is a
// `readonly` property, which the extension serves by a getter; what may hold a credential is behind
// a method. It is never loaded: the extension defines these classes. The extension's
// `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Native\MessageFormat {
    use Exception;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    final class Number
    {
        /** @throws ValueError */
        public function __construct(#[SensitiveParameter] string $text) {}

        public function __toString(): string {}
    }

    final class Message
    {
        /** @throws Unreadable|ValueError */
        public static function parse(#[SensitiveParameter] string $text, string $syntax = 'mf2'): self {}

        /** @return array<string, array{kinds: list<string>, start: int, end: int}> */
        public function arguments(): array {}

        /**
         * @return list<array{kind: string, name: string, start: int, end: int, meant: ?string}>
         *
         * @throws ValueError
         */
        public function check(string $locale): array {}

        /** @return list<array{kind: string, name: string, start: int, end: int, meant: ?string}> */
        public function compare(Message $source): array {}
    }

    final class Formatter
    {
        /** @throws ValueError|TypeError */
        public function __construct(string $locale, ?bool $isolate = null, ?callable $functions = null) {}

        /**
         * @param array<array-key, mixed> $arguments
         *
         * @throws ValueError|TypeError
         */
        public function format(Message $message, #[SensitiveParameter] ?array $arguments = null): Formatted {}
    }

    final class Formatted
    {
        public function __toString(): string {}

        /** @return list<string|array<string, mixed>> */
        public function parts(): array {}

        /** @return list<array{kind: string, start: int, end: int}> */
        public function errors(): array {}
    }

    final class PluralRules
    {
        /** @throws ValueError */
        public static function cardinal(string $locale): self {}

        /** @throws ValueError */
        public static function ordinal(string $locale): self {}

        /** @throws ValueError|TypeError */
        public function category(#[SensitiveParameter] int|float|string|Number $number): string {}

        /** @return array<string, string> */
        public function categories(): array {}

        /**
         * @return array<string, array{
         *     integers: list<string>, more_integers: bool, decimals: list<string>, more_decimals: bool
         * }>
         */
        public function samples(): array {}
    }

    final class PluralForms
    {
        /** @throws Unreadable */
        public static function parse(#[SensitiveParameter] string $value): self {}

        /** @throws Unreadable */
        public static function fromHeader(#[SensitiveParameter] string $header): ?self {}

        public function nplurals(): int {}

        /** @throws Unevaluable|ValueError */
        public function evaluate(string $count): string {}

        /** @throws ValueError */
        public function form(string $count): int {}

        /**
         * @return array{
         *     forms: list<list<string>>,
         *     names: list<?string>,
         *     findings: list<array<string, mixed>>,
         *     agrees: bool,
         * }
         *
         * @throws ValueError
         */
        public function categories(string $locale): array {}

        public function __toString(): string {}
    }

    final class Unreadable extends Exception
    {
        /** @var mixed every error, each `['kind' => …, 'start' => …, 'end' => …]` */
        public $errors;
    }

    final class Unevaluable extends Exception
    {
        /** @var mixed `division_by_zero` or `too_deep` */
        public $kind;
    }
}
