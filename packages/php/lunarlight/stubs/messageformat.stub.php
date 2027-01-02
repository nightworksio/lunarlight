<?php

// The classes ext-lunarlight registers for `messageformat`, as PHP declares them, for an analysis
// and for an editor, under `Lunarlight\MessageFormat\`. A plain value is a `readonly` property,
// which the extension serves by a getter; what may hold a credential is behind a method. It is
// never loaded: the extension defines these classes. The extension's `tests/StubTest.php` holds
// each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\MessageFormat {
    use Exception;
    use InvalidArgumentException;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use RuntimeException;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    final class Number
    {
        /** @throws ValueError */
        public function __construct(#[SensitiveParameter] string $text)
        {
        }

        /** @throws ValueError */
        public static function of(#[SensitiveParameter] string $text): self
        {
        }

        public function __toString(): string
        {
        }
    }

    final class Message
    {
        /** The longest message that is read, in bytes. */
        public const int MOST_BYTES = 65_536;

        /** How deep messages within a message are nested, at most. */
        public const int MOST_DEPTH = 32;

        /** @throws Unreadable|ValueError */
        public static function parse(#[SensitiveParameter] string $text, string $syntax = 'mf2'): self
        {
        }

        /** @return array<string, array{kinds: list<string>, start: int, end: int}> */
        public function arguments(): array
        {
        }

        /**
         * @return list<array{kind: string, name: string, start: int, end: int, meant: ?string}>
         *
         * @throws ValueError
         */
        public function check(string $locale): array
        {
        }

        /** @return list<array{kind: string, name: string, start: int, end: int, meant: ?string}> */
        public function compare(Message $source): array
        {
        }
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
    final class FunctionError extends Exception implements Refusal
    {
        public readonly string $reason;

        /** @throws ValueError */
        public function __construct(string $reason)
        {
        }

        /** What is wrong, in `snake_case`: the name it has in every language. */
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

    final class Formatter
    {
        /** How many bytes of values are written before the rest are left out. */
        public const int MOST_BYTES = 1_048_576;

        /** How many times one message calls the application's functions; a call past it is `too_many_calls`. */
        public const int MOST_CALLS = 64;

        /**
         * `$functions` are the application's own, by their names: a `MessageFunction`, or a callable
         * that only formats.
         *
         * @param array<string, MessageFunction|callable>|null $functions
         *
         * @throws ValueError|TypeError
         */
        public function __construct(string $locale, ?bool $isolate = null, ?array $functions = null)
        {
        }

        /**
         * An argument that is a list of strings is a list, or an array of integer keys read in order.
         *
         * @param array<array-key, mixed> $arguments
         *
         * @throws ValueError|TypeError
         */
        public function format(Message $message, #[SensitiveParameter] ?array $arguments = null): Formatted
        {
        }
    }

    final class Formatted
    {
        public function __toString(): string
        {
        }

        /** @return list<string|array<string, mixed>> */
        public function parts(): array
        {
        }

        /** @return list<array{kind: string, line: int, start: int, end: int}> */
        public function errors(): array
        {
        }
    }

    final class PluralRules
    {
        /** @throws ValueError */
        public static function cardinal(string $locale): self
        {
        }

        /** @throws ValueError */
        public static function ordinal(string $locale): self
        {
        }

        /** @throws ValueError|TypeError */
        public function category(#[SensitiveParameter] int|float|string|Number $number): string
        {
        }

        /** @return array<string, string> */
        public function categories(): array
        {
        }

        /**
         * Its categories, each with CLDR's samples of the numbers it is for, by name, in the order of
         * CLDR, so that an editor can show them beside the field of each.
         *
         * @return array<string, Samples>
         */
        public function samples(): array
        {
        }
    }

    /** CLDR's samples of the numbers a plural category is for. Only the extension makes one. */
    final class Samples
    {
        /** @var list<Sample> whole numbers, at most 8 */
        public readonly array $integers;

        /** Whether CLDR has more whole numbers than these. */
        public readonly bool $moreIntegers;

        /** @var list<Sample> numbers with a fraction, at most 8: none for a category of whole numbers alone */
        public readonly array $decimals;

        /** Whether CLDR has more numbers with a fraction than these. */
        public readonly bool $moreDecimals;
    }

    /**
     * A number, or a range of them, as CLDR writes a sample: `2~4` is 2, 3 and 4, and `0.0~1.5` every
     * number with one digit after the point between. Only the extension makes one.
     */
    final class Sample
    {
        /** The first number, as CLDR writes it: `1.0` is not `1`. */
        public readonly string $first;

        /** The last number, which is the first for a sample that is no range. */
        public readonly string $last;

        /** The sample as CLDR writes it: the number, or a range as `first~last`. */
        public function __toString(): string
        {
        }
    }

    final class PluralForms
    {
        /** The longest value that is read, in bytes: the room the largest expression takes as it is written. */
        public const int MOST_BYTES = 5140;

        /** The most nodes an expression has. */
        public const int MOST_NODES = 256;

        /** How deep an expression is nested, at most. */
        public const int MOST_DEPTH = 32;

        /** The most forms a header names. */
        public const int MOST_FORMS = 6;

        /** How deep an evaluation goes before it stops. */
        public const int EVALUATED_DEPTH = 100;

        /** @throws Unreadable */
        public static function parse(#[SensitiveParameter] string $value): self
        {
        }

        /** @throws Unreadable */
        public static function fromHeader(#[SensitiveParameter] string $header): ?self
        {
        }

        public function nplurals(): int
        {
        }

        /** @throws Unevaluable|ValueError */
        public function evaluate(string $count): string
        {
        }

        /** @throws ValueError */
        public function form(string $count): int
        {
        }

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
        public function categories(string $locale): array
        {
        }

        public function __toString(): string
        {
        }
    }

    /** A message that cannot be read. Its message names the first error. Only the extension makes one. */
    final class Unreadable extends InvalidArgumentException implements Explain, Refusal
    {
        /** @var list<array{kind: string, line: int, start: int, end: int}> every error */
        public readonly array $errors;

        private function __construct()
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

    /** An expression of gettext that has no value for a count. Only the extension makes one. */
    final class Unevaluable extends RuntimeException implements Explain, Refusal
    {
        /** `division_by_zero` or `too_deep`, the name it has in every language. */
        public readonly string $reason;

        private function __construct()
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

    /**
     * How a message is written as a pseudo-localised one of the same syntax: its letters accented,
     * each text lengthened by a share in 100, and all it says in brackets.
     */
    final class Pseudo
    {
        /** The most a text is lengthened by, in 100. */
        public const int MOST_SHARE = 200;

        /** The longest bracket, in bytes of UTF-8. */
        public const int MOST_BRACKET_BYTES = 16;

        /** @throws PseudoRefused */
        public function __construct(bool $accents, int $share, string $open, string $close)
        {
        }

        /**
         * The options of `accented`, `bracketed` or `expanded`.
         *
         * @throws ValueError
         */
        public static function preset(string $name): self
        {
        }

        /** @throws Unreadable|PseudoRefused|ValueError */
        public function write(#[SensitiveParameter] string $text, string $syntax = 'mf2'): string
        {
        }

        /**
         * A plain message of Laravel: each segment by itself, and its condition, the `|` and
         * every `:name` as they are.
         *
         * @throws PseudoRefused
         */
        public function laravel(#[SensitiveParameter] string $text): string
        {
        }

        /**
         * A text in a syntax of the caller's own, around the ranges of its bytes to keep: each the
         * first byte and the one after the last, in their order.
         *
         * @param array<int, array{int, int}> $keep
         *
         * @throws PseudoRefused|TypeError
         */
        public function keeping(#[SensitiveParameter] string $text, array $keep): string
        {
        }

        /**
         * A message as `write` writes it, but for what of its texts is in the ranges of its bytes to
         * keep, as `keeping` takes them: that is written as it is, with the escapes of the syntax.
         *
         * @param array<int, array{int, int}> $keep
         *
         * @throws Unreadable|PseudoRefused|TypeError|ValueError
         */
        public function writeKeeping(#[SensitiveParameter] string $text, array $keep, string $syntax = 'mf2'): string
        {
        }

        /**
         * A plain message of Laravel as `laravel` writes it, but for what is in the ranges of its
         * bytes to keep, as `keeping` takes them.
         *
         * @param array<int, array{int, int}> $keep
         *
         * @throws PseudoRefused|TypeError
         */
        public function laravelKeeping(#[SensitiveParameter] string $text, array $keep): string
        {
        }
    }

    /**
     * Options past their bounds, a message that would be written too long, or a range to keep out
     * of its place. Only the extension makes one.
     */
    final class PseudoRefused extends InvalidArgumentException implements Explain, Refusal
    {
        /**
         * `share_out_of_bounds`, `bracket_too_long`, `bracket_character`, `pseudo_too_long` or
         * `keep_out_of_place`, the name it has in every language.
         */
        public readonly string $reason;

        private function __construct()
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
}
