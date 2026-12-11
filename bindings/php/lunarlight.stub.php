<?php

// The classes ext-lunarlight registers, as PHP declares them, for the analysis of the
// packages that hand their work to it and for an editor. It is never loaded: the extension
// defines these classes. `tests/StubTest.php` holds each method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Native {
    /** What the guard build counted. */
    final class Guard
    {
        /** @return array<string, int> how often each method was called, by `Class::method` */
        public static function calls(): array {}
    }
}

namespace Lunarlight\Native\Locale {
    final class Tag
    {
        public static function parse(string $text): self {}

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
        public static function parse(string $text): self {}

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
        public static function filter(array $ranges, array $available): array {}

        /**
         * @param list<Range> $ranges
         * @param list<Tag> $available
         */
        public static function lookup(array $ranges, array $available): ?Tag {}

        /**
         * @param list<Tag> $tags
         *
         * @return list<Tag>
         */
        public static function fallbacks(array $tags): array {}
    }

    final class AcceptLanguage
    {
        public static function read(string $header): self {}

        /** @return list<Range> */
        public function ranges(): array {}

        /** @return list<Range> */
        public function refused(): array {}

        /** @param list<Tag> $available */
        public function lookup(array $available): ?Tag {}
    }

    final class Spelling
    {
        public static function read(\Lunarlight\Locale\Spelling|string $spelling, string $text): Tag {}

        public static function write(\Lunarlight\Locale\Spelling|string $spelling, Tag $tag): string {}
    }
}

namespace Lunarlight\Native\MessageFormat {
    final class Number
    {
        /** @throws \ValueError */
        public function __construct(#[\SensitiveParameter] string $text) {}

        public function __toString(): string {}
    }

    final class Message
    {
        /** @throws Unreadable|\ValueError */
        public static function parse(#[\SensitiveParameter] string $text, string $syntax = 'mf2'): self {}

        /** @return array<string, array{kinds: list<string>, start: int, end: int}> */
        public function arguments(): array {}

        /**
         * @return list<array{kind: string, name: string, start: int, end: int, meant: ?string}>
         *
         * @throws \ValueError
         */
        public function check(string $locale): array {}

        /** @return list<array{kind: string, name: string, start: int, end: int, meant: ?string}> */
        public function compare(Message $source): array {}
    }

    final class Formatter
    {
        /** @throws \ValueError|\TypeError */
        public function __construct(string $locale, ?bool $isolate = null, ?callable $functions = null) {}

        /**
         * @param array<array-key, mixed> $arguments
         *
         * @throws \ValueError|\TypeError
         */
        public function format(Message $message, #[\SensitiveParameter] ?array $arguments = null): Formatted {}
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
        /** @throws \ValueError */
        public static function cardinal(string $locale): self {}

        /** @throws \ValueError */
        public static function ordinal(string $locale): self {}

        /** @throws \ValueError|\TypeError */
        public function category(#[\SensitiveParameter] int|float|string|Number $number): string {}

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
        public static function parse(#[\SensitiveParameter] string $value): self {}

        /** @throws Unreadable */
        public static function fromHeader(#[\SensitiveParameter] string $header): ?self {}

        public function nplurals(): int {}

        /** @throws Unevaluable|\ValueError */
        public function evaluate(string $count): string {}

        /** @throws \ValueError */
        public function form(string $count): int {}

        /**
         * @return array{
         *     forms: list<list<string>>,
         *     names: list<?string>,
         *     findings: list<array<string, mixed>>,
         *     agrees: bool,
         * }
         *
         * @throws \ValueError
         */
        public function categories(string $locale): array {}

        public function __toString(): string {}
    }

    final class Unreadable extends \Exception
    {
        /** @var mixed every error, each `['kind' => …, 'start' => …, 'end' => …]` */
        public $errors;
    }

    final class Unevaluable extends \Exception
    {
        /** @var mixed `division_by_zero` or `too_deep` */
        public $kind;
    }
}

namespace Lunarlight\Native\Redact {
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

        /** @return list<self> */
        public static function standard(): array {}
    }

    final class Report implements \Countable, \JsonSerializable
    {
        public function count(?string $rule = null): int {}

        /** @return array<string, int> */
        public function toArray(): array {}

        public function jsonSerialize(): object {}
    }

    final class Redactor
    {
        public const int LONGEST_LINE = 65536;

        /**
         * @param ?list<Shape> $shapes
         * @param ?array<string|list<string>> $known a value under a key that is a number has no
         *                                           name, and a list of values is named by its key
         */
        public function __construct(
            string $marker = '[REDACTED]',
            ?Keys $keys = null,
            ?array $shapes = null,
            #[\SensitiveParameter]
            ?array $known = null,
        ) {}

        public function text(#[\SensitiveParameter] string $text, ?Report $report = null): string {}

        public function value(#[\SensitiveParameter] mixed $value, ?Report $report = null): mixed {}

        public function stream(int $longest_line = 65536): Stream {}
    }

    final class Stream
    {
        public readonly Report $report;

        public function push(#[\SensitiveParameter] string $piece): string {}

        public function finish(): string {}
    }

    final class Gate
    {
        /** @param list<string> $secrets */
        public function __construct(#[\SensitiveParameter] array $secrets) {}

        public function finds(#[\SensitiveParameter] string $text): bool {}
    }

    final class Alike
    {
        /** @param list<int> $hex */
        public function __construct(bool $uuids, array $hex, bool $moments) {}

        /**
         * @return ?list<string>
         *
         * @throws \TypeError where a value is no JSON the engine reads
         */
        public function difference(#[\SensitiveParameter] mixed $held, #[\SensitiveParameter] mixed $taken): ?array {}
    }

    final class Spelling
    {
        public static function of(string $spelling, #[\SensitiveParameter] string $value): string {}

        /** @return list<string> */
        public static function spellings(#[\SensitiveParameter] string $value, bool $either_case): array {}
    }
}

namespace Lunarlight\Native\Statement {
    final class Format
    {
        /** @return list<string> */
        public static function names(): array {}

        /** @throws \ValueError */
        public static function named(string $name): string {}

        public static function detect(#[\SensitiveParameter] string $bytes): ?string {}
    }

    final class Options
    {
        /**
         * @param array<array-key, mixed> $limits
         *
         * @throws \ValueError
         */
        public function __construct(int $year, ?array $limits = null) {}
    }

    final class Reader
    {
        /**
         * @return list<Statement>
         *
         * @throws Unreadable|\ValueError
         */
        public static function read(
            #[\SensitiveParameter]
            string $bytes,
            Options $options,
            ?string $format = null,
        ): array {}
    }

    final class Statement
    {
        public function toArray(): mixed {}

        public function toJson(): string {}

        public function check(): mixed {}
    }

    final class Unreadable extends \Exception
    {
        /** @var mixed the name of the refusal in every language, such as `malformed` */
        public $kind;
    }
}

namespace Lunarlight\Native\Webhook {
    final class Key
    {
        public readonly ?string $id;

        public function __construct(#[\SensitiveParameter] string $secret, #[\SensitiveParameter] ?string $id = null) {}

        public function expose(): string {}
    }

    final class Sent
    {
        public readonly string $method;

        public function __construct(#[\SensitiveParameter] string $method, #[\SensitiveParameter] string $url) {}

        public function expose(): string {}
    }

    final class Scheme
    {
        public readonly string $name;

        public static function vendor(\Lunarlight\Webhook\Vendor|string $vendor): self {}

        public static function body(
            string $header,
            string $prefix = '',
            \Lunarlight\Webhook\Hash|string|null $hash = null,
            \Lunarlight\Webhook\Encoding|string|null $encoding = null,
        ): self {}

        public static function stamped(string $header, string $label = 'v1'): self {}

        public static function token(string $header): self {}
    }

    final class Verifier
    {
        public function __construct(
            \Lunarlight\Webhook\Vendor|Scheme|string $vendor,
            #[\SensitiveParameter]
            Key|string ...$keys,
        ) {}

        /**
         * @param array<array<?string>|string> $headers
         *
         * @throws \Lunarlight\Webhook\Refused
         */
        public function verify(
            #[\SensitiveParameter]
            array $headers,
            #[\SensitiveParameter]
            string $body,
            ?Sent $sent = null,
            ?\DateTimeInterface $now = null,
        ): Verified {}
    }

    final class PrivateKey
    {
        public readonly ?string $id;

        public function __construct(#[\SensitiveParameter] string $pem, #[\SensitiveParameter] ?string $id = null) {}
    }

    final class Signer
    {
        public function __construct(
            \Lunarlight\Webhook\Vendor|Scheme|string $vendor,
            #[\SensitiveParameter]
            Key|PrivateKey|string $key,
        ) {}

        /**
         * @return array<string, string>
         *
         * @throws \Lunarlight\Webhook\Unsigned
         */
        public function sign(
            #[\SensitiveParameter]
            string $body,
            ?\DateTimeInterface $at = null,
            #[\SensitiveParameter]
            ?string $id = null,
            ?Sent $sent = null,
        ): array {}
    }

    final class Verified
    {
        public readonly \Lunarlight\Webhook\Proof $proof;

        public readonly ?string $id;

        public readonly ?\DateTimeImmutable $until;

        /** @throws \Lunarlight\Webhook\Refused */
        public function once(\Lunarlight\Webhook\Seen $seen, \DateTimeInterface $until): self {}
    }

    final class OpenId
    {
        /** @param list<string> $issuers */
        public function __construct(array $issuers, string $audience, #[\SensitiveParameter] string $email) {}

        public static function google(string $audience, #[\SensitiveParameter] string $email): self {}

        /**
         * @param array<array<?string>|string> $headers
         *
         * @throws \Lunarlight\Webhook\Refused
         */
        public function verify(
            #[\SensitiveParameter]
            array $headers,
            Jwks $keys,
            ?\DateTimeInterface $now = null,
        ): Verified {}
    }

    final class Jwks
    {
        /** @throws \Lunarlight\Webhook\Refused */
        public static function read(#[\SensitiveParameter] string $json): self {}

        /** The text the keys were read from. */
        public function exposeJson(): string {}
    }

    final class IdTokenRules
    {
        /**
         * @param list<string> $issuers
         * @param list<string> $audiences
         * @param list<string> $algorithms
         * @param array{leeway?: ?int, maxAge?: ?int, lifetime?: ?int, fewestRsaBits?: ?int, profile?: ?string} $within
         * @param array<string> $claims
         */
        public function __construct(
            array $issuers,
            array $audiences,
            ?string $party,
            #[\SensitiveParameter]
            ?string $nonce,
            array $algorithms,
            array $within,
            #[\SensitiveParameter]
            array $claims,
        ) {}

        /** @throws \Lunarlight\Webhook\Refused */
        public function check(
            #[\SensitiveParameter]
            string $token,
            Jwks $keys,
            ?\DateTimeInterface $now = null,
        ): IdToken {}

        /** @throws \Lunarlight\Webhook\Refused */
        public function screen(
            #[\SensitiveParameter]
            string $token,
            ?\DateTimeInterface $now = null,
        ): Screened {}
    }

    final class Screened
    {
        public readonly string $issuer;

        public readonly ?string $keyId;
    }

    final class IdToken
    {
        public readonly string $issuer;

        public readonly Verified $verified;

        public function subject(): string {}

        public function claim(string $name): ?string {}
    }
}
