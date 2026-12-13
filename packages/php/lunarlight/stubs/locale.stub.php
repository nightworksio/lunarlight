<?php

// The classes ext-lunarlight registers for `locale`, as PHP declares them, for an analysis and for
// an editor: its enums, exceptions and interfaces under their final names, `Lunarlight\Locale\`,
// and the other classes under `Lunarlight\Native\Locale\`. A plain value is a `readonly` property,
// which the extension serves by a getter; what may hold a credential is behind a method. It is
// never loaded: the extension defines these classes. The extension's `tests/StubTest.php` holds
// each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Locale {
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
    final class TagError extends \InvalidArgumentException
    {
        public readonly Fault $fault;

        /** The subtag it is about, which is empty where two hyphens meet, or null for a tag too long. */
        public readonly ?string $subtag;

        public function __construct(Fault $fault, #[\SensitiveParameter] ?string $subtag = null) {}
    }

    /** A system that writes a language its own way: `pt_BR` for `pt-BR` in a POSIX locale. */
    enum Spelling: string
    {
        case Posix = 'posix';
        case Android = 'android';
        case Underscored = 'underscored';
        case Bcp47 = 'bcp47';

        /** @throws TagError */
        public function read(#[\SensitiveParameter] string $text): \Lunarlight\Native\Locale\Tag {}

        /**
         * The language `text` spells in whichever system wrote it, and that system.
         *
         * @return array{0: \Lunarlight\Native\Locale\Tag, 1: self}
         *
         * @throws TagError
         */
        public static function readAny(#[\SensitiveParameter] string $text): array {}

        /** @throws TagError */
        public function write(\Lunarlight\Native\Locale\Tag $tag): string {}
    }
}

namespace Lunarlight\Native\Locale {
    final class Tag
    {
        public static function parse(#[\SensitiveParameter] string $text): self {}

        public function __toString(): string {}

        public function language(): ?string {}

        public function extlang(): ?string {}

        public function script(): ?string {}

        public function region(): ?string {}

        /** @return list<string> */
        public function variants(): array {}

        public function extensions(): ?string {}

        public function privateUse(): ?string {}

        public function canonical(): self {}

        public function validate(): void {}

        public function maximize(): self {}

        public function minimize(): self {}

        public function englishName(): ?string {}

        public function ownName(): ?string {}

        public static function named(#[\SensitiveParameter] string $name): ?self {}

        /** @return 'ltr'|'rtl' */
        public function direction(): string {}
    }

    final class Range
    {
        public static function parse(#[\SensitiveParameter] string $text): self {}

        public static function of(Tag $tag): self {}

        public function __toString(): string {}

        public function matches(Tag $tag): bool {}
    }

    final class Languages
    {
        public static function isIso6391(#[\SensitiveParameter] string $code): bool {}

        /** @return list<string> */
        public static function shortened(#[\SensitiveParameter] string $text): array {}

        /**
         * @param list<Range> $ranges
         * @param list<Tag> $available
         *
         * @return list<Tag> the very tags it was handed
         */
        public static function filter(
            #[\SensitiveParameter]
            array $ranges,
            #[\SensitiveParameter]
            array $available,
        ): array {}

        /**
         * @param list<Range> $ranges
         * @param list<Tag> $available
         */
        public static function lookup(
            #[\SensitiveParameter]
            array $ranges,
            #[\SensitiveParameter]
            array $available,
        ): ?Tag {}

        /**
         * @param list<Tag> $tags
         *
         * @return list<Tag>
         */
        public static function fallbacks(#[\SensitiveParameter] array $tags): array {}
    }

    final class AcceptLanguage
    {
        public static function read(string $header): self {}

        /** @return list<Range> */
        public function ranges(): array {}

        /** @return list<Range> */
        public function refused(): array {}

        /** @param list<Tag> $available */
        public function lookup(#[\SensitiveParameter] array $available): ?Tag {}
    }
}
