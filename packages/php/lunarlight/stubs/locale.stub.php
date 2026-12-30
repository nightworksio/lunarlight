<?php

// The classes ext-lunarlight registers for `locale`, as PHP declares them, for an analysis and for
// an editor, under `Lunarlight\Locale\`. It is never loaded: the extension defines these classes.
// The extension's `tests/StubTest.php` holds each class, property and method here to the
// extension's own.

declare(strict_types=1);

namespace Lunarlight\Locale {
    use InvalidArgumentException;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use SensitiveParameter;

    /** The kind of a {@see TagError}, by the name it has in every language. */
    enum Fault: string
    {
        case TooLong = 'too_long';
        case Malformed = 'malformed';
        case Repeated = 'repeated';
        case Unregistered = 'unregistered';
        case Unspellable = 'unspellable';
        case NoLikelySubtags = 'no_likely_subtags';
        case NotUtf8 = 'not_utf8';
    }

    /** Why a text is not a language tag, or not one that can be used. */
    final class TagError extends InvalidArgumentException implements Explain, Refusal
    {
        public readonly Fault $reason;

        /** The subtag it is about, which is empty where two hyphens meet, or null for a tag too long. */
        public readonly ?string $subtag;

        public function __construct(Fault $reason, #[SensitiveParameter] ?string $subtag = null)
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

    /** Which way a language is written, by the name it has in every language. */
    enum Direction: string
    {
        /** Left to right, as English is. */
        case Ltr = 'ltr';

        /** Right to left, as Arabic and Hebrew are. */
        case Rtl = 'rtl';
    }

    /** A system that writes a language its own way: `pt_BR` for `pt-BR` in a POSIX locale. */
    enum Spelling: string
    {
        case Posix = 'posix';
        case Android = 'android';
        case Underscored = 'underscored';
        case Bcp47 = 'bcp47';

        /** @throws TagError */
        public function read(#[SensitiveParameter] string $text): Tag
        {
        }

        /**
         * The language `text` spells in whichever system wrote it, and that system.
         *
         * @return array{0: Tag, 1: self}
         *
         * @throws TagError
         */
        public static function readAny(#[SensitiveParameter] string $text): array
        {
        }

        /** @throws TagError */
        public function write(Tag $tag): string
        {
        }
    }

    /**
     * A well-formed language tag (RFC 5646), such as `nl-BE` or `zh-Hant-TW`, written in the case
     * the RFC recommends. Its subtags need not exist: {@see Tag::validate()} asks the registry.
     */
    final class Tag
    {
        /** The longest tag that is read, in bytes. */
        public const int MOST_BYTES = 128;

        public static function parse(#[SensitiveParameter] string $text): self
        {
        }

        public function __toString(): string
        {
        }

        public function language(): ?string
        {
        }

        public function extlang(): ?string
        {
        }

        public function script(): ?string
        {
        }

        public function region(): ?string
        {
        }

        /** @return list<string> */
        public function variants(): array
        {
        }

        public function extensions(): ?string
        {
        }

        public function privateUse(): ?string
        {
        }

        public function canonical(): self
        {
        }

        public function validate(): void
        {
        }

        public function maximize(): self
        {
        }

        public function minimize(): self
        {
        }

        public function englishName(): ?string
        {
        }

        public function ownName(): ?string
        {
        }

        public static function named(#[SensitiveParameter] string $name): ?self
        {
        }

        /** Which way the language is written. */
        public function direction(): Direction
        {
        }

        /**
         * What is known of how the language addresses its reader. `unknown` says no list is held,
         * and nothing of the language.
         *
         * @return array{
         *     addressing: 'words'|'one_way'|'unknown',
         *     formal?: list<array{word: string, exact: bool, ambiguous: bool, ambiguous_at_start: bool}>,
         *     informal?: list<array{word: string, exact: bool, ambiguous: bool, ambiguous_at_start: bool}>,
         * }
         */
        public function addressing(): array
        {
        }

        /**
         * The words of a text that address its reader, each with where it is in the text's bytes.
         *
         * @return array{
         *     addressing: 'words'|'one_way'|'unknown',
         *     marks?: list<array{
         *         address: 'formal'|'informal',
         *         word: string,
         *         ambiguous: bool,
         *         start: int<0, max>,
         *         end: int<0, max>,
         *     }>,
         * }
         */
        public function addressMarks(#[SensitiveParameter] string $text): array
        {
        }
    }

    /** What someone asks for: a language tag, or a pattern of one. */
    final class Range
    {
        public static function parse(#[SensitiveParameter] string $text): self
        {
        }

        public static function of(Tag $tag): self
        {
        }

        public function __toString(): string
        {
        }

        public function matches(Tag $tag): bool
        {
        }
    }

    final class Languages
    {
        public static function isIso6391(#[SensitiveParameter] string $code): bool
        {
        }

        /** @return list<string> */
        public static function shortened(#[SensitiveParameter] string $text): array
        {
        }

        /**
         * @param list<Range> $ranges
         * @param list<Tag> $available
         *
         * @return list<Tag> the very tags it was handed
         */
        public static function filter(
            #[SensitiveParameter]
            array $ranges,
            #[SensitiveParameter]
            array $available,
        ): array {
        }

        /**
         * @param list<Range> $ranges
         * @param list<Tag> $available
         */
        public static function lookup(
            #[SensitiveParameter]
            array $ranges,
            #[SensitiveParameter]
            array $available,
        ): ?Tag {
        }

        /**
         * @param list<Tag> $tags
         *
         * @return list<Tag>
         */
        public static function fallbacks(#[SensitiveParameter] array $tags): array
        {
        }
    }

    /** What an `Accept-Language` header asks for (RFC 9110, 12.5.4). */
    final class AcceptLanguage
    {
        /** How many entries of a header are read. */
        public const int MOST_ENTRIES = 32;

        public static function read(#[SensitiveParameter] string $header): self
        {
        }

        /** @return list<Range> */
        public function ranges(): array
        {
        }

        /** @return list<Range> */
        public function refused(): array
        {
        }

        /** @param list<Tag> $available */
        public function lookup(#[SensitiveParameter] array $available): ?Tag
        {
        }
    }
}
