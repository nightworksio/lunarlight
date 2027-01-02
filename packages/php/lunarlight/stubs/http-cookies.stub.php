<?php

// The classes ext-lunarlight registers for `http`'s cookies, under `Lunarlight\Http\`, as PHP
// declares them, for an analysis and for an editor: a cookie read and written, a `Cookie` header,
// and a jar that keeps cookies and offers them back. A cookie is a session, so its value is a
// `Secret` throughout, and a jar shows none of what it keeps. A plain value is a `readonly`
// property, which the extension serves by a getter. It is never loaded: the extension defines these
// classes. The extension's `tests/StubTest.php` holds each class, property and method here to the
// extension's own.

declare(strict_types=1);

namespace Lunarlight\Http {
    use DateTimeImmutable;
    use DateTimeInterface;
    use InvalidArgumentException;
    use Lunarlight\Clock\Clock;
    use Lunarlight\Problem;
    use Lunarlight\Secret\Secret;
    use Lunarlight\Secret\SecretText;
    use Psr\Clock\ClockInterface;
    use RuntimeException;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /** Where a cookie may be sent from another site, as its `SameSite` says. */
    enum SameSite: string
    {
        /** Only with a request the site itself started. */
        case Strict = 'Strict';

        /**
         * With a request the site started, and with a top-level navigation to it from elsewhere.
         */
        case Lax = 'Lax';

        /** With every request. A browser asks for `Secure` beside it. */
        case None = 'None';
    }

    /**
     * A cookie: its name, its value as a `Secret`, and its attributes. Each attribute is set on a
     * copy, which is refused where it would not read back as it was given.
     */
    final class SetCookie
    {
        /** The most bytes of a cookie's name and value together. */
        public const int MOST_BYTES = 4096;

        /** The longest a cookie lives, in seconds: 400 days. */
        public const int MOST_MAX_AGE = 34560000;

        /** Its name. */
        public readonly string $name;

        /** When it expires, as its `Expires` says, or `null`. */
        public readonly ?DateTimeImmutable $expiresAt;

        /** How long it lives, in seconds, as its `Max-Age` says, or `null`. */
        public readonly ?int $maxAgeSeconds;

        /** Its `Domain`, as written, or `null`. */
        public readonly ?string $domainNamed;

        /** Its `Path`, as written, or `null`. */
        public readonly ?string $pathNamed;

        /** Its `SameSite`, or `null`. */
        public readonly ?SameSite $sameSiteNamed;

        /**
         * The cookie `name` of `value`, with no attribute.
         *
         * @throws CookieError of `name` where the name is no token, or of `value` where the value
         *                     holds a byte a cookie does not, and a ValueError where it is not
         *                     UTF-8
         */
        public function __construct(string $name, #[SensitiveParameter] Secret $value)
        {
        }

        /**
         * `text`, one `Set-Cookie` value, read as a user agent reads it, or `null` where it is no
         * cookie.
         */
        public static function parse(#[SensitiveParameter] string $text): ?SetCookie
        {
        }

        /**
         * The same cookie, expiring at `at`, a `DateTimeInterface`.
         *
         * @throws TypeError where `at` is no date
         */
        public function expires(DateTimeInterface $at): SetCookie
        {
        }

        /**
         * The same cookie, living `seconds`, at most 400 days.
         *
         * @throws ValueError where `seconds` is below zero
         */
        public function maxAge(int $seconds): SetCookie
        {
        }

        /**
         * The same cookie, sent to `domain` and every host under it.
         *
         * @throws CookieError of `attribute` where it would not read back
         */
        public function domain(string $domain): SetCookie
        {
        }

        /** The same cookie, sent below `path` alone. */
        public function path(string $path): SetCookie
        {
        }

        /** The same cookie, sent over `https` alone. */
        public function secure(): SetCookie
        {
        }

        /** The same cookie, kept from a page's scripts. */
        public function httpOnly(): SetCookie
        {
        }

        /** The same cookie, sent from another site as `sameSite` says. */
        public function sameSite(SameSite $sameSite): SetCookie
        {
        }

        /** Whether it is `Secure`. */
        public function isSecure(): bool
        {
        }

        /** Whether it is `HttpOnly`. */
        public function isHttpOnly(): bool
        {
        }

        /** Its value. */
        public function value(): Secret
        {
        }

        /** It as a `Set-Cookie` writes it, its value a secret. */
        public function header(): SecretText
        {
        }

        /**
         * What a dump shows of it: its `Set-Cookie` with its value redacted.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array
        {
        }
    }

    /** The `Cookie` header of a request: read into each name and value, and written from them. */
    final class Cookies
    {
        /** The most bytes of a `Cookie` header that is read. */
        public const int MOST_HEADER_BYTES = 16384;

        private function __construct()
        {
        }

        /**
         * Each cookie of `header`, a `Cookie` header, as a pair of its name and its value, in
         * order.
         *
         * @return list<array{string, Secret}>
         */
        public static function read(#[SensitiveParameter] string $header): array
        {
        }

        /**
         * The `Cookie` header carrying `pairs`, each a name and its value, a text or a `Secret`, as
         * RFC 6265 writes one: `a=1; b=2`.
         *
         * @param list<array{string, string|Secret}> $pairs
         * @throws CookieError of `name` or `value` where a name is no token or a value holds a byte
         *                     a cookie does not, and a TypeError where a member is no such pair
         */
        public static function header(#[SensitiveParameter] array $pairs): SecretText
        {
        }
    }

    /** Why a cookie, or a `Cookie` header, is not written. */
    enum CookieKind: string
    {
        /** The name is no token. */
        case Name = 'name';

        /** The value is not one a cookie holds. */
        case Value = 'value';

        /** An attribute would not read back as it was given. */
        case Attribute = 'attribute';
    }

    /** A cookie that is not written, as it would not read back. */
    final class CookieError extends InvalidArgumentException implements Problem\Explain, Problem\Refusal
    {
        /** What is wrong. */
        public readonly CookieKind $reason;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): CookieKind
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

    /** Which requests a cookie is sent with. */
    enum Scope: string
    {
        /**
         * Those to the scheme, host and port that set it, and no other: a `Domain` widens nothing.
         */
        case Origin = 'origin';

        /**
         * Those RFC 6265 sends it with: to the host that set it on any port and over either scheme,
         * or to the domain its `Domain` names and every host under it.
         */
        case Host = 'host';
    }

    /**
     * A cookie jar. By default each cookie is held to the scheme, host and port that set it, so
     * services on one address are handed none of each other's sessions; `Scope::Host` keeps them as
     * RFC 6265 does. Either way a cookie is checked as RFC 6265bis checks one, lives as its
     * `Max-Age` or `Expires` says and never past 400 days, and is held to so many for one origin
     * and in all, the one used longest ago going first.
     */
    final class Jar
    {
        /**
         * The most cookies kept for one origin, or one domain by host, unless the jar is told
         * otherwise.
         */
        public const int PER_KEY = 50;

        /** The most cookies kept in all, unless the jar is told otherwise. */
        public const int TOTAL = 3000;

        /** How it keeps cookies. */
        public readonly Scope $keptBy;

        /**
         * A jar told the time by `clock`, a `Lunarlight\Clock\Clock` or a PSR-20 `ClockInterface`,
         * or PHP's own where it is left out, keeping cookies by `scope`, at most `perKey` for one
         * origin and `total` in all, and refusing a `Domain` that has one label or that the rules
         * make a public suffix: those of the Public Suffix List the extension carries where
         * `publicSuffixList` is true, and `publicSuffixes`, each a line of the list as its file
         * writes it. A jar that keeps cookies by host takes the list: without it a `Domain` of
         * `co.uk` is sent to every site under `co.uk`.
         *
         * @param list<string>|null $publicSuffixes
         * @throws TypeError where `clock` is no clock or a suffix no text, and a ValueError where a
         *                   count is below 1
         */
        public function __construct(
            Clock|ClockInterface|null $clock = null,
            Scope $scope = Scope::Origin,
            int $perKey = Jar::PER_KEY,
            int $total = Jar::TOTAL,
            ?array $publicSuffixes = null,
            bool $publicSuffixList = false,
        ) {
        }

        /**
         * Keeps `cookie`, as the answer to a request to `url` set it.
         *
         * @throws JarError naming why it is not kept, and what the clock throws
         */
        public function set(#[SensitiveParameter] string $url, SetCookie $cookie): void
        {
        }

        /**
         * The `Cookie` header of a request to `url`, or `null` where it carries none: the cookies
         * it belongs to, the longest path first.
         */
        public function header(#[SensitiveParameter] string $url): ?SecretText
        {
        }

        /** How many cookies it holds that have not expired. */
        public function count(): int
        {
        }

        /** Lets go of every cookie it holds. */
        public function clear(): void
        {
        }

        /**
         * What a dump shows of it: how it keeps cookies, and nothing of them.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array
        {
        }
    }

    /** Why a jar does not keep a cookie. */
    enum JarKind: string
    {
        /** There is no URL it can be kept for. */
        case Url = 'url';

        /** It holds a control character. */
        case Character = 'character';

        /** Its name and value are past 4096 bytes. */
        case TooLong = 'too_long';

        /** Its `Domain` is one the host is not within. */
        case Domain = 'domain';

        /** Its `Domain` is a public suffix. */
        case PublicSuffix = 'public_suffix';

        /** It is `Secure` and was set over plain `http`. */
        case Secure = 'secure';

        /** Plain `http` would set it in place of a secure one. */
        case Overwrite = 'overwrite';

        /** It is `SameSite=None` without `Secure`. */
        case SameSite = 'same_site';

        /** Its name has a prefix it does not hold to. */
        case Prefix = 'prefix';
    }

    /** A cookie a jar does not keep: why. It names nothing of the cookie. */
    final class JarError extends RuntimeException implements Problem\Explain, Problem\Refusal
    {
        /** What is wrong. */
        public readonly JarKind $reason;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): JarKind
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
