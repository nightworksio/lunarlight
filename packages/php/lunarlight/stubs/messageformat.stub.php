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

    /**
     * A value as a function is given it: the value, a `Number` where it is a number, and the options
     * the function that resolved it gives the next with it, each such a value itself.
     *
     * @phpstan-type Input array{
     *     value: string|Number|list<string>,
     *     options: array<string, array{value: string|Number|list<string>, options: array<string, mixed>}>,
     * }
     *
     * What a function resolves a value to: text alone, which selects nothing, or the value another
     * function is given, its options, its text or `['error' => …]`, the kind of the error that stops
     * it, its direction, whether it selects, and the kinds of what is wrong though there is an answer.
     * A direction that is null is none; any other field that is null, or that is not named here, is
     * refused. A list of strings, as a value, the keys a selector matches and finds bad, and the
     * kinds of the errors, is a list, or an array of integer keys read in order; an array with a
     * string key is a map, and is refused.
     *
     * @phpstan-type Resolved string|array{
     *     value: mixed,
     *     text: string|array{error: string},
     *     options?: array<string, array{value: mixed, options?: array<string, mixed>}>,
     *     direction?: 'ltr'|'rtl'|null,
     *     selects?: bool,
     *     errors?: list<string>,
     * }
     */
    interface MessageFunction
    {
        /**
         * The value `$call` resolves to: `$call` is `['locale' => …, 'operand' => ?Input, 'options' =>
         * array<string, Input>, 'variable' => list<string>]`, `variable` naming the options whose value
         * is a variable's.
         *
         * @param array{locale: string, operand: ?Input, options: array<string, Input>, variable: list<string>} $call
         *
         * @return Resolved
         *
         * @throws FunctionError
         */
        public function format(#[SensitiveParameter] array $call): mixed;

        /**
         * The keys of `$keys` that `$value`, which this function resolved and said it selects by,
         * matches in `$locale`, the locale the message is written for, best first, and those it
         * finds bad.
         *
         * @param Input $value
         * @param list<string> $keys
         *
         * @return array{matches: list<string>, bad?: list<string>}
         *
         * @throws FunctionError
         */
        public function select(#[SensitiveParameter] array $value, array $keys, string $locale): array;
    }

    /**
     * What a function of an application's own throws where it cannot answer, by one of MF2's five
     * kinds: `bad_operand`, `bad_option`, `bad_selector`, `bad_variant_key` and
     * `unsupported_operation`. The message is written with the error, as it is for a function of the
     * engine's own.
     */
    final class FunctionError extends Exception
    {
        public readonly string $kind;

        /** @throws ValueError */
        public function __construct(string $kind) {}
    }

    final class Formatter
    {
        /**
         * `$functions` are the application's own, by their names: a `MessageFunction`, or a callable
         * that only formats.
         *
         * @param array<string, MessageFunction|callable>|null $functions
         *
         * @throws ValueError|TypeError
         */
        public function __construct(string $locale, ?bool $isolate = null, ?array $functions = null) {}

        /**
         * An argument that is a list of strings is a list, or an array of integer keys read in order.
         *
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
