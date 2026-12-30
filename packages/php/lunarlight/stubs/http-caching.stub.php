<?php

// The classes ext-lunarlight registers for `http`, under `Lunarlight\Http\`, as PHP declares them,
// for an analysis and for an editor: how long an answer is kept and by whom, and a request's
// conditions weighed against the version a server has. The stubs of `http` are a file for each part
// of it, `http-<part>.stub.php`. It is never loaded: the extension defines these classes. The
// extension's `tests/StubTest.php` holds each class, property and method here to the extension's
// own.

declare(strict_types=1);

namespace Lunarlight\Http {
    use InvalidArgumentException;
    use Lunarlight\Problem;
    use TypeError;
    use ValueError;

    /** Why directives are no `CacheControl`. */
    enum CacheControlFault: string
    {
        /** There are none. */
        case Empty = 'empty';

        /** One is given twice. */
        case Repeated = 'repeated';

        /** Two say opposite things. */
        case Contradiction = 'contradiction';
    }

    /** Directives that are no `CacheControl`: why. */
    final class CacheControlError extends InvalidArgumentException implements Problem\Explain, Problem\Refusal
    {
        /** What is wrong. */
        public readonly CacheControlFault $reason;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): CacheControlFault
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

    /** One thing a `CacheControl` tells a cache of an answer. Only the extension makes one. */
    final class CacheDirective
    {
        private function __construct()
        {
        }

        /** Any cache may keep it, whatever credential the request carried. */
        public static function public(): CacheDirective
        {
        }

        /** Its one client's own cache may keep it, and none that several share. */
        public static function private(): CacheDirective
        {
        }

        /** No cache keeps it. */
        public static function noStore(): CacheDirective
        {
        }

        /** A cache that keeps it asks whether it still holds before each use. */
        public static function noCache(): CacheDirective
        {
        }

        /** It is handed on as it is, not compressed or made smaller. */
        public static function noTransform(): CacheDirective
        {
        }

        /** Once it is past its time, it is not used without asking. */
        public static function mustRevalidate(): CacheDirective
        {
        }

        /** As `mustRevalidate()`, for a cache several share. */
        public static function proxyRevalidate(): CacheDirective
        {
        }

        /** Only a cache that understands its status keeps it. */
        public static function mustUnderstand(): CacheDirective
        {
        }

        /** It does not change while it is fresh, so a reload does not ask (RFC 8246). */
        public static function immutable(): CacheDirective
        {
        }

        /**
         * It is fresh for `seconds`.
         *
         * @throws ValueError where `seconds` is below zero
         */
        public static function maxAge(int $seconds): CacheDirective
        {
        }

        /**
         * It is fresh for `seconds` in a cache several share.
         *
         * @throws ValueError where `seconds` is below zero
         */
        public static function sharedMaxAge(int $seconds): CacheDirective
        {
        }

        /**
         * Once it is past its time, it may be used for `seconds` while a cache asks for another (RFC
         * 5861).
         *
         * @throws ValueError where `seconds` is below zero
         */
        public static function staleWhileRevalidate(int $seconds): CacheDirective
        {
        }

        /**
         * Once it is past its time, it may be used for `seconds` where asking for another fails (RFC
         * 5861).
         *
         * @throws ValueError where `seconds` is below zero
         */
        public static function staleIfError(int $seconds): CacheDirective
        {
        }
    }

    /**
     * A `Cache-Control` of an answer: what it tells each cache on its way, each directive once and
     * none contradicting another. Only the extension makes one.
     */
    final class CacheControl
    {
        /** The most seconds a directive names, 2^31: a longer time is written as that. */
        public const int MOST_SECONDS = 2_147_483_648;

        private function __construct()
        {
        }

        /**
         * The answer's `directives`, in their order.
         *
         * @param array<array-key, CacheDirective> $directives
         *
         * @throws CacheControlError where there are none, one is given twice or two say opposite things,
         *                           such as `public` and `no-store`
         * @throws TypeError where a member of `directives` is no `CacheDirective`
         */
        public static function of(array $directives): CacheControl
        {
        }

        /** `private, no-store`: the answer is its one client's, and no cache keeps it. */
        public static function unkept(): CacheControl
        {
        }

        /**
         * The `Cache-Control` whose value is `text`, several lines of it joined with commas, or `null`
         * where it is not one `of()` makes.
         */
        public static function read(string $text): ?CacheControl
        {
        }

        /** Whether it holds the directive `name`, whatever time that names. */
        public function holds(string $name): bool
        {
        }

        /**
         * The same, kept by no cache that several clients share: `private` first, and without what is
         * said to such a cache alone.
         */
        public function unshared(): CacheControl
        {
        }

        /** The header's value. */
        public function write(): string
        {
        }
    }

    /** What a request's conditions make of the version a server has. */
    enum Weighed: string
    {
        /** The request is carried out, and answered as one with no condition. */
        case Holds = 'holds';

        /** The client holds the version there is: a `304`. */
        case NotModified = 'not_modified';

        /** The request is for another version: a `412`, and nothing is done. */
        case Failed = 'failed';
    }

    /**
     * An entity tag: what a version is told from others by, and whether it is weak, which says that
     * two versions are as good as one another and not that they are the same bytes. Only the
     * extension makes one.
     */
    final class EntityTag
    {
        /** Whether it is weak. */
        public readonly bool $weak;

        /** The tag as an `ETag` writes it. */
        public readonly string $written;

        private function __construct()
        {
        }

        /**
         * `text` as one tag, whole, such as `"v1"` or `W/"v1"`, in printable ASCII, or `null` where it
         * is not written so.
         */
        public static function read(string $text): ?EntityTag
        {
        }

        /**
         * The strong tag of the body whose SHA-256 is `digest`, as `hash('sha256', $body, true)`
         * answers it: two bodies of one tag are the same bytes. It is of the body as it is sent, so of
         * one that is compressed, after it was.
         *
         * @throws ValueError where `digest` is not 32 bytes
         */
        public static function ofSha256(string $digest): EntityTag
        {
        }

        /** Whether the two are the same bytes' tag: neither is weak, and they say the same. */
        public function strongly(EntityTag $other): bool
        {
        }

        /** Whether the two say the same, weak or not. */
        public function weakly(EntityTag $other): bool
        {
        }
    }

    /**
     * The version a server has of what a request names: its entity tag, and the second it was last
     * changed at, each where it is known. Each change answers a new one. Only the extension makes
     * one.
     */
    final class Revision
    {
        private function __construct()
        {
        }

        /** A version nothing is known of but that there is one. */
        public static function untold(): Revision
        {
        }

        /** The same, told by `tag`. */
        public function tagged(EntityTag $tag): Revision
        {
        }

        /**
         * The same, last changed at the second `seconds` since 1970, as `getTimestamp()` answers it, or
         * `null` where that is before 1970 or past the last moment an HTTP date is written of.
         */
        public function modified(int $seconds): ?Revision
        {
        }

        /**
         * The headers an answer of it says it in, `etag` and `last-modified`, each where it is known.
         *
         * @return list<array{string, string}>
         */
        public function write(): array
        {
        }
    }

    /**
     * The conditions a request is to be answered under: its `If-Match`, `If-Unmodified-Since`,
     * `If-None-Match`, `If-Modified-Since` and `If-Range`, and whether it reads. Only the extension
     * makes one.
     */
    final class Conditions
    {
        private function __construct()
        {
        }

        /**
         * The conditions of a request of `method`, spelt as HTTP spells it, whose headers are
         * `headers`, of which it holds those of its conditions alone.
         */
        public static function read(string $method, Headers $headers): Conditions
        {
        }

        /**
         * What they make of `held`, the version there is, or of there being none where it is `null`, in
         * the order RFC 9110, section 13.2.2 gives. `*` names whatever version there is. A time that
         * cannot be read is passed over; a list of tags that cannot be read is passed over by a request
         * that reads, and fails one that changes something.
         */
        public function weigh(?Revision $held = null): Weighed
        {
        }

        /**
         * Whether a part of `held` may be answered, as the request's `If-Range` has it: where it names
         * none, and where it names `held` by a strong tag, or by the very second it was last changed at
         * where it has no tag, as two versions may be of one second. Where it may not, the whole is
         * answered.
         */
        public function letsAPartOf(Revision $held): bool
        {
        }

        /**
         * Whether a `304` carries the header `name` that its `200` would, in any case: every one but
         * those that say what a body is (RFC 9110, section 15.4.5), and but `Last-Modified` where the
         * version is `tagged`, as the tag tells it better.
         */
        public static function notModifiedKeeps(string $name, bool $tagged): bool
        {
        }
    }
}
