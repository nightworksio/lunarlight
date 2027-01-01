<?php

// The classes ext-lunarlight registers for `jsonld`, as PHP declares them, for an analysis and for an
// editor, under `Lunarlight\JsonLd\`. A plain value is a `readonly` property, which the extension
// serves by a getter. It is never loaded: the extension defines these classes. The extension's
// `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\JsonLd {
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use RuntimeException;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /** Why a text is not read as a duration. */
    enum DurationReason: string
    {
        /** The text is not written as ISO 8601 writes a duration. */
        case Syntax = 'syntax';

        /** The duration counts years or months, which have no one length. */
        case Calendar = 'calendar';

        /** The duration is longer than {@see Duration::MOST_SECONDS}. */
        case TooLong = 'too_long';
    }

    /**
     * Why a text is not read as a duration. It holds nothing of the text. Only the extension makes one.
     * Where the extension carries `problem`, it explains itself as the problem its reader sees.
     */
    final class DurationError extends RuntimeException implements Explain, Refusal
    {
        /** What is wrong. */
        public readonly DurationReason $reason;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): DurationReason
        {
        }

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        /**
         * This refusal, explained as the problem `code`: what happened, what it means and what to do,
         * with the refusal's message as its detail.
         */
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
     * How much of a page is read, how deep its elements are read, how far into each block a node is
     * taken, and the limits each block's JSON is read within. A page past its bytes is not read at
     * all. Each method that sets one answers new limits.
     */
    final class Limits
    {
        /** The most bytes of a page that are read, unless the limits say otherwise: 10 MiB. */
        public const int PAGE_BYTES = 10_485_760;

        /** How deep the elements of a page are read, unless the limits say otherwise. */
        public const int HTML_DEPTH = 512;

        /** How many members below a block's own value a node is taken, unless the limits say otherwise. */
        public const int DEPTH = 6;

        /** The crate's own limits: each its constant, and a mebibyte and 128 deep for each block's JSON. */
        public function __construct()
        {
        }

        /**
         * The same limits, reading no page of more than `bytes` bytes: one is not read, has no blocks,
         * and stops with `too_large` at the byte past the bound.
         *
         * @throws ValueError where `bytes` is below 0
         */
        public function pageBytes(int $bytes): self
        {
        }

        /**
         * The same limits, reading the elements of a page at most `depth` deep. A page nested deeper
         * stops being read at the element past it, and keeps every block before it.
         *
         * @throws ValueError where `depth` is below 0
         */
        public function htmlDepth(int $depth): self
        {
        }

        /**
         * The same limits, taking a node at most `depth` members below its block's own value: 0 takes
         * what a block states at its top, its arrays and its `@graph` flattened.
         *
         * @throws ValueError where `depth` is below 0
         */
        public function depth(int $depth): self
        {
        }

        /** The same limits, reading each block's JSON within `limits`. A block past them is skipped. */
        public function json(\Lunarlight\Json\Limits $limits): self
        {
        }

        /** The most bytes of a page that are read. */
        public function mostPageBytes(): int
        {
        }

        /** How deep the elements of a page are read. */
        public function mostHtmlDepth(): int
        {
        }

        /** How many members below a block's own value a node is taken. */
        public function mostDepth(): int
        {
        }

        /** The limits each block's JSON is read within. */
        public function jsonLimits(): \Lunarlight\Json\Limits
        {
        }
    }

    /**
     * How a page is read: the {@see Limits} it is read within, and the vocabularies whose full IRIs
     * name a type by its name. Each method that sets one answers new options.
     */
    final class Options
    {
        /** The crate's own options: its own limits, and schema.org's vocabulary at both of its addresses. */
        public function __construct()
        {
        }

        /** The same options, reading a page within `limits`. */
        public function limits(Limits $limits): self
        {
        }

        /**
         * The same options, naming a type written as an IRI that one of `iris` begins, followed by a
         * name, by that name. They are tried in order, and none at all leaves every IRI as it is
         * written.
         *
         * @param list<string> $iris
         * @throws TypeError where one of `iris` is not a string
         */
        public function vocabularies(array $iris): self
        {
        }

        /** The limits a page is read within. */
        public function readWithin(): Limits
        {
        }

        /**
         * The vocabularies whose IRIs name a type by its name, in the order they are tried.
         *
         * @return list<string>
         */
        public function vocabularyIris(): array
        {
        }

        /**
         * The name a type written `written` stands for: what follows the first vocabulary that begins
         * it, where something does, and otherwise itself, as a node names its types.
         */
        public function term(string $written): string
        {
        }
    }

    /**
     * One JSON-LD block of a page: where its raw text is, and the text its JSON is read from. Only
     * the extension makes one.
     */
    final class Block
    {
        /** Where its raw text starts, in bytes of the page. */
        public readonly int $start;

        /** Where its raw text ends, in bytes of the page: where the element ends, or the page does. */
        public readonly int $end;

        private function __construct()
        {
        }

        /**
         * Its text as a browser reads it, with HTML's references read only where it is not JSON as
         * written, and each carriage return, line feed or tab written as it is inside one of its
         * strings taken as its escape. It is a method, and no property, so that a block that is
         * dumped shows where it is and not what it says.
         */
        public function text(): string
        {
        }
    }

    /**
     * Where reading a page stopped before its end, and why: a page of more bytes than the limits
     * read, elements nested deeper than they read, or a tag the page ends in. Only the extension
     * makes one. Where the extension carries `problem`, it explains itself as the problem its reader
     * sees.
     */
    final class Stop implements Explain
    {
        /**
         * Where it stopped, in bytes of the page: the start of the tag too deep, or of the tag cut,
         * or, for a page too large, the first byte past the limit.
         */
        public readonly int $at;

        /** The line of the page {@see Stop::$at} is on, counted from 1. */
        public readonly int $pageLine;

        /**
         * The limit the page passed, in bytes for `too_large` and in elements within one another
         * for `too_deep`.
         */
        public readonly ?int $limit;

        private function __construct()
        {
        }

        /** Why, in `snake_case`, the same in every language: `too_large`, `too_deep` or `syntax`. */
        public function kind(): string
        {
        }

        /**
         * This stop, explained as the problem `code`: what happened, what it means and what to do,
         * with its line as the detail.
         */
        public function explain(Code $code): Problem
        {
        }
    }

    /**
     * A block that is not JSON, or is past the options' limits, and why: the JSON reader's refusal of
     * it, read as a {@see \Lunarlight\Json\JsonError} reads one. It holds nothing of the block. Only
     * the extension makes one.
     */
    final class Skipped
    {
        /** The index of the block among the page's blocks, counted from 0. */
        public readonly int $block;

        /** Why its JSON is refused. */
        public readonly \Lunarlight\Json\Reason $reason;

        /** Where its JSON is refused, in bytes of the block's text. */
        public readonly int $at;

        /** The line of the block's text {@see Skipped::$at} is on, counted from 1. */
        public readonly int $textLine;

        /** The limit passed, for a block too large or too deep. */
        public readonly ?int $limit;

        private function __construct()
        {
        }

        /** Why its JSON is refused. */
        public function reason(): \Lunarlight\Json\Reason
        {
        }

        /** Why, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }
    }

    /**
     * A thing a block describes: an object of its JSON, the block it is in and how deep. Its JSON,
     * its path and its types are methods, and no properties, so that a node that is dumped shows
     * where it is and not what it says. Only the extension makes one.
     */
    final class Node
    {
        /** The index of its block among the page's blocks, counted from 0. */
        public readonly int $block;

        /**
         * How many members below its block's own value it is, the items of arrays and the nodes of
         * `@graph` not counted: 0 for what a block states at its top.
         */
        public readonly int $depth;

        /** Where its object starts, in bytes of its block's text. */
        public readonly int $start;

        /** Where its object ends, in bytes of its block's text. */
        public readonly int $end;

        private function __construct()
        {
        }

        /** The JSON text of its object, as its block writes it. */
        public function json(): string
        {
        }

        /** The JSON pointer to its object from its block's own value, as RFC 6901 writes one. */
        public function pointer(): string
        {
        }

        /**
         * The path to its object from its block's own value: each key a string, and each index of an
         * array an integer.
         *
         * @return list<string|int>
         */
        public function path(): array
        {
        }

        /**
         * The types its `@type` names, in order: the string it is, or each string of the array it is.
         * A type named by a full IRI in one of the options' vocabularies is its name.
         *
         * @return list<string>
         */
        public function types(): array
        {
        }

        /**
         * Whether one of its types is `name`, written as its name or as its full IRI in one of the
         * options' vocabularies. Case counts, as it does in JSON-LD.
         */
        public function is(string $name): bool
        {
        }
    }

    /**
     * A page's JSON-LD blocks, in the order they are written, and where reading it stopped. Only
     * {@see Page::read()} makes one.
     */
    final class Page
    {
        /** The type of a script that holds JSON-LD. */
        public const string TYPE = 'application/ld+json';

        /**
         * Every block found, in order.
         *
         * @var list<Block>
         */
        public readonly array $blocks;

        /** Where reading the page stopped before its end, or `null` where the whole page was read. */
        public readonly ?Stop $stop;

        private function __construct()
        {
        }

        /**
         * The JSON-LD blocks of `html`, the bytes a page was fetched as, found as a browser finds
         * them, within `options`, or the crate's own. Bytes that are not UTF-8 are read as U+FFFD, and
         * a block's place and a stop's are told in the bytes `html` holds. A block ends where a
         * browser ends it, at its first `</script`, so one with `</script` in a string is skipped; a
         * script in a comment or in an element whose text is raw is no block. A page of more bytes than
         * the limits read is not read: it has no blocks, and stops with `too_large` at the first byte
         * past them.
         */
        public static function read(string $html, ?Options $options = null): self
        {
        }

        /** The options it was read with, which its data is read with. */
        public function options(): Options
        {
        }

        /**
         * Each block that is not JSON, or is past the options' limits, in order.
         *
         * @return list<Skipped>
         */
        public function skipped(): array
        {
        }

        /**
         * The things the blocks describe, in the order they are written: every object reached from a
         * block's own value through arrays and `@graph`, at the same depth, and through any other
         * member's value, a step deeper, to the options' depth. What `@context` holds is no node.
         *
         * @return list<Node>
         */
        public function nodes(): array
        {
        }
    }

    /**
     * A length of time, as an ISO 8601 duration counts it: whole seconds and the nanoseconds past
     * them. A recipe's cooking time and an episode's length are written so.
     */
    final class Duration
    {
        /** The longest duration read, in seconds: the most an integer of PHP holds. */
        public const int MOST_SECONDS = PHP_INT_MAX;

        /** Its whole seconds. */
        public readonly int $seconds;

        /** The nanoseconds past its whole seconds. */
        public readonly int $nanoseconds;

        /**
         * `seconds` and `nanoseconds` past them, or none.
         *
         * @throws ValueError where `seconds` is below 0, or `nanoseconds` is not from 0 to 999999999
         */
        public function __construct(int $seconds, ?int $nanoseconds = null)
        {
        }

        /**
         * The length of time the ISO 8601 duration `text` says: `P`, then any of years, months, weeks
         * and days in that order, then `T` and any of hours, minutes and seconds in that order. The
         * last part may have a fraction, read exactly, a part of a nanosecond taken as a whole one. A
         * week is 7 days and a day 24 hours.
         *
         * No trace shows `text`, which may be anything a caller was handed.
         *
         * @throws DurationError for a text not written so, years or months that are not zero, or a
         *                       duration longer than {@see Duration::MOST_SECONDS}
         */
        public static function read(#[SensitiveParameter] string $text): self
        {
        }

        /**
         * It, written as an ISO 8601 duration of hours, minutes and seconds: `PT1H2M3S`, the parts that
         * are zero left out, and `PT0S` for no time at all.
         */
        public function write(): string
        {
        }
    }

    /** JSON written into a page. Its methods are static, and nothing makes one. */
    final class Script
    {
        private function __construct()
        {
        }

        /**
         * `json`, a JSON text, as the text of a script element: each `<` written as `\u003c` and each
         * `&` as `\u0026`, so that no value can end the element, open a comment in it or read as a
         * reference, and a byte order mark before it left out. It is read first, within `limits`,
         * or the JSON reader's own.
         *
         * @throws \Lunarlight\Json\JsonError where the text is not one JSON value, or is past the limits
         */
        public static function text(
            #[SensitiveParameter]
            string $json,
            ?\Lunarlight\Json\Limits $limits = null,
        ): string {
        }

        /**
         * `json` as a whole `<script type="application/ld+json">` element, its text written by
         * {@see Script::text()}.
         *
         * @throws \Lunarlight\Json\JsonError as {@see Script::text()} throws one
         */
        public static function element(
            #[SensitiveParameter]
            string $json,
            ?\Lunarlight\Json\Limits $limits = null,
        ): string {
        }
    }
}
