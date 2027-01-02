<?php

// The classes ext-lunarlight registers for `http`, under `Lunarlight\Http\`, as PHP declares them,
// for an analysis and for an editor: a path template, and what it is filled with. The stubs of
// `http` are a file for each part of it, `http-<part>.stub.php`. A plain value is a `readonly`
// property, which the extension serves by a getter; what may hold a credential is behind a method,
// and hands it over as a `Secret` or a `SecretText`. It is never loaded: the extension defines
// these classes. The extension's `tests/StubTest.php` holds each class, property and method here to
// the extension's own.

declare(strict_types=1);

namespace Lunarlight\Http {
    use InvalidArgumentException;
    use Lunarlight\Problem;
    use SensitiveParameter;

    /**
     * A path template: segments after a `/`, each of text and parameters in braces, no two side by
     * side and none named twice. The last may be `{+name}`, which takes the rest of a path.
     */
    final class PathTemplate
    {
        /** The most bytes of a template. */
        public const int MOST_BYTES = 2048;

        /** The template, as it was written. */
        public readonly string $template;

        /**
         * The names of its parameters, in the order they appear.
         *
         * @var list<string>
         */
        public readonly array $parameters;

        /**
         * The name of the parameter that takes the rest of a path, where the template ends in one,
         * `/files/{+path}`, or `null`.
         */
        public readonly ?string $rest;

        /**
         * `text` as a template.
         *
         * @throws TemplateError naming what is wrong with it
         */
        public function __construct(#[SensitiveParameter] string $text)
        {
        }

        /**
         * `value` as a segment writes it: each byte escaped but letters, digits and `-._~`, so a
         * value is never read as anything but itself.
         */
        public static function encodeSegment(#[SensitiveParameter] string $value): string
        {
        }

        /** Whether `value` can be a whole segment of a path: not empty, `.` or `..`. */
        public static function isSegmentValue(#[SensitiveParameter] string $value): bool
        {
        }

        /**
         * Each parameter's value as `path` writes it, by its name, or `null` where the path is none
         * of the template's.
         *
         * @return array<string, string>|null
         */
        public function matches(#[SensitiveParameter] string $path): ?array
        {
        }

        /**
         * The path the template is with `values`, a value by each parameter's name, each written as
         * `encodeSegment()` writes it, and the rest of a path so between its `/`s.
         *
         * @param array<string, string> $values
         * @throws FillError of `missing`, `unknown`, `empty` or `dot`, naming the parameter and
         *                   never its value, and a TypeError where a value is no text
         */
        public function fill(#[SensitiveParameter] array $values): string
        {
        }

        /**
         * As `fill()`, the path put below `base`, a URL with no query and no fragment.
         *
         * @param array<string, string> $values
         * @throws FillError of `base` where the base holds a query or a fragment
         */
        public function under(
            #[SensitiveParameter]
            string $base,
            #[SensitiveParameter]
            array $values,
        ): string {
        }
    }

    /** Why a text is no path template. */
    enum TemplateFault: string
    {
        /** It is longer than 2048 bytes. */
        case TooLong = 'too_long';

        /** It does not start with `/`. */
        case Relative = 'relative';

        /** A byte is not one a path holds as it is. */
        case Character = 'character';

        /** A segment is empty. */
        case EmptySegment = 'empty_segment';

        /** A segment is `.` or `..`. */
        case DotSegment = 'dot_segment';

        /** A `{` is not closed. */
        case Unclosed = 'unclosed';

        /** A `}` was not opened. */
        case Unopened = 'unopened';

        /** A `{` is inside a parameter. */
        case Nested = 'nested';

        /** A parameter's name is empty or no name. */
        case Name = 'name';

        /** A parameter is named twice. */
        case Repeated = 'repeated';

        /** Two parameters are side by side, which no path tells apart. */
        case Adjacent = 'adjacent';

        /** A parameter that takes the rest of a path is not the whole last segment. */
        case Rest = 'rest';
    }

    /** A text that is no path template: why. */
    final class TemplateError extends InvalidArgumentException implements Problem\Explain, Problem\Refusal
    {
        /** What is wrong. */
        public readonly TemplateFault $reason;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): TemplateFault
        {
        }

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        public function explain(Problem\Code $code): Problem\Problem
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

    /** Why a path template is not filled. */
    enum FillFault: string
    {
        /** A parameter was given no value. */
        case Missing = 'missing';

        /** A value was given for a parameter the template does not have. */
        case Unknown = 'unknown';

        /** A parameter was given two values. */
        case Repeated = 'repeated';

        /** A parameter was given an empty value. */
        case Empty = 'empty';

        /** A value makes its segment `.` or `..`. */
        case Dot = 'dot';

        /** The base holds a query or a fragment. */
        case Base = 'base';
    }

    /**
     * A path template that is not filled: why, and the parameter, whose name is the template's;
     * never a value, as a path may carry a token.
     */
    final class FillError extends InvalidArgumentException implements Problem\Explain, Problem\Refusal
    {
        /** What is wrong. */
        public readonly FillFault $reason;

        /** The parameter the fault is of, or `null` for a base that holds a query or a fragment. */
        public readonly ?string $parameter;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): FillFault
        {
        }

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        public function explain(Problem\Code $code): Problem\Problem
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
