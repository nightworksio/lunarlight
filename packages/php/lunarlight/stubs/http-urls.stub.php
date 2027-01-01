<?php

// The classes ext-lunarlight registers for `http`, under `Lunarlight\Http\`, as PHP declares them,
// for an analysis and for an editor: links, references, a request's target, a base and an
// authority, and an idempotency key. The stubs of `http` are a file for each part of it,
// `http-<part>.stub.php`. A plain value is a `readonly` property, which the extension serves by a
// getter; what may hold a credential is behind a method, and hands it over as a `Secret` or a
// `SecretText`. It is never loaded: the extension defines these classes. The extension's
// `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Http {
    use InvalidArgumentException;
    use Lunarlight\Problem;
    use Lunarlight\Secret\Secret;
    use Lunarlight\Secret\SecretText;
    use SensitiveParameter;
    use ValueError;

    /**
     * A link read strictly: its target as written, checked as a URI reference, its relations as its
     * first `rel` names them, and its parameters, each name in lower case. Only the extension makes
     * one.
     */
    final class Link
    {
        /** The most bytes of the fields that are read together. */
        public const int MOST_BYTES = 16384;

        /** The most links that are read. */
        public const int MOST_LINKS = 64;

        /** The most parameters of one link. */
        public const int MOST_PARAMETERS = 16;

        /**
         * Its relations, as its first `rel` names them, in order.
         *
         * @var list<string>
         */
        public readonly array $relations;

        private function __construct()
        {
        }

        /**
         * Each link of `field`, a `Link` field, or of several joined by commas, in order; a field
         * not written as RFC 8288 says is refused whole.
         *
         * @return list<Link>
         * @throws LinkError of `too_long`, `too_many` or `malformed`
         */
        public static function parse(#[SensitiveParameter] string $field): array
        {
        }

        /**
         * As `parse()`, but each link that cannot be read is passed over.
         *
         * @return list<Link>
         * @throws LinkError of `too_long` or `too_many`
         */
        public static function parseLenient(#[SensitiveParameter] string $field): array
        {
        }

        /**
         * Each link of `field` read as it is written, its target unchecked, for a caller that
         * judges the target itself.
         *
         * @return list<WrittenLink>
         */
        public static function parseAsWritten(#[SensitiveParameter] string $field): array
        {
        }

        /** Its target, as written and unresolved. */
        public function target(): SecretText
        {
        }

        /** Whether `relation` is one of its relations, in any case. */
        public function is(string $relation): bool
        {
        }

        /** The value of its parameter `name`, in any case, or `null`. */
        public function parameter(string $name): ?SecretText
        {
        }

        /**
         * Each parameter, its name in lower case and its value, empty where it has none, in order.
         *
         * @return list<array{string, SecretText}>
         */
        public function parameters(): array
        {
        }

        /**
         * What a dump shows of it: its relations and the names of its parameters.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array
        {
        }
    }

    /**
     * A link read as it is written, its target unchecked: what a caller that judges a target itself
     * reads. Only the extension makes one.
     */
    final class WrittenLink
    {
        /**
         * Its relations, as its first `rel` names them, in order.
         *
         * @var list<string>
         */
        public readonly array $relations;

        private function __construct()
        {
        }

        /** Its target as written, unchecked: the caller judges it. */
        public function targetUnchecked(): SecretText
        {
        }

        /** Whether `relation` is one of its relations, in any case. */
        public function is(string $relation): bool
        {
        }

        /** The value of its parameter `name`, in any case, or `null`. */
        public function parameter(string $name): ?SecretText
        {
        }

        /**
         * Each parameter, its name in lower case and its value, in order.
         *
         * @return list<array{string, SecretText}>
         */
        public function parameters(): array
        {
        }

        /**
         * What a dump shows of it: its relations and the names of its parameters.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array
        {
        }
    }

    /** Why links are not read. */
    enum LinkFault: string
    {
        /** The fields are longer than 16 KiB together. */
        case TooLong = 'too_long';

        /** They hold more than 64 links, or a link more than 16 parameters. */
        case TooMany = 'too_many';

        /** They are not written as RFC 8288 writes them. */
        case Malformed = 'malformed';
    }

    /** Links that are not read: why, and nothing of them. */
    final class LinkError extends InvalidArgumentException implements Problem\Explain, Problem\Refusal
    {
        /** What is wrong. */
        public readonly LinkFault $reason;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): LinkFault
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

    /**
     * The splitter and the resolver of URI references. A reference may hold a login or a signed
     * address's token, so each is a `SensitiveParameter`.
     */
    final class Reference
    {
        private function __construct()
        {
        }

        /**
         * `text` split into the five parts of a URI reference, as RFC 3986's Appendix B splits one:
         * `scheme`, `authority`, `query` and `fragment` each `null` where it has none, and `path`,
         * empty where it has none.
         *
         * @return array{scheme: ?string, authority: ?string, path: string, query: ?string, fragment: ?string}
         */
        public static function split(#[SensitiveParameter] string $text): array
        {
        }

        /**
         * `reference` resolved against `base`, or `null` where the base has no scheme and so is no
         * base.
         */
        public static function resolve(
            #[SensitiveParameter]
            string $base,
            #[SensitiveParameter]
            string $reference,
        ): ?string {
        }
    }

    /**
     * A request's target in origin form (RFC 9112, section 3.2.1), as its bytes arrived, in the
     * normal form: a path of segments that are none of empty, `.` and `..`, each byte one a target
     * holds as it is or escaped once, and a query whose names are not encoded. Its query may carry
     * a token, so it is handed over only by a method, as a secret. Only the extension makes one.
     */
    final class Target
    {
        /**
         * The most bytes of a target that is read, unless a bound is given: what RFC 9112 asks
         * every server to take.
         */
        public const int MOST_BYTES = 8000;

        private function __construct()
        {
        }

        /**
         * `raw` read as a request's target, within `most` bytes, its query as `query` says.
         *
         * @throws TargetError naming the first rule of the normal form it breaks, and the first
         *                     byte that breaks it, and a ValueError where `most` is below zero
         */
        public static function read(
            #[SensitiveParameter]
            string $raw,
            int $most = Target::MOST_BYTES,
            QueryReading $query = QueryReading::Strict,
        ): Target {
        }

        /**
         * The target, as its bytes arrived: its path, and its query as a secret, which an OAuth
         * callback's `code` or an `access_token` may be carried in.
         */
        public function target(): SecretText
        {
        }

        /** The path, everything before the first `?`, as it arrived. */
        public function path(): string
        {
        }

        /**
         * Each segment of the path, decoded once: a `%2F` stays inside its segment.
         *
         * @return list<string>
         */
        public function segments(): array
        {
        }

        /** The query, everything after the first `?`, as it arrived, or `null` where there is no `?`. */
        public function query(): ?Secret
        {
        }

        /**
         * The query's parameters in the order they came, each its name and its value, `null` where
         * it carries no `=`, as they arrived.
         *
         * @return list<array{string, ?Secret}>
         */
        public function pairs(): array
        {
        }

        /**
         * What a dump shows of it: its path without a key in it, and its query withheld.
         *
         * @return array{path: string, query: ?string}
         */
        public function __debugInfo(): array
        {
        }
    }

    /** How the query of a request's target is read. Its path is read one way. */
    enum QueryReading: string
    {
        /** As RFC 3986 writes a query. */
        case Strict = 'strict';

        /**
         * As its client wrote it, such as `?x=a|b` or `?ids[]=1`: every byte of ASCII that is
         * seen but `#`, and no name that holds a `%`.
         */
        case AsWritten = 'as_written';
    }

    /** The first rule of the normal form a request's target breaks, in the order they are asked. */
    enum TargetKind: string
    {
        /** It is longer than is read. */
        case TooLong = 'too_long';

        /** It does not start with `/`. */
        case NotOrigin = 'not_origin';

        /** A segment of its path is empty, `.` or `..`. */
        case Segment = 'segment';

        /** A byte is not one a target holds as it is. */
        case Character = 'character';

        /** A `%` starts no escape. */
        case Escape = 'escape';

        /** An escape is of a control byte. */
        case Control = 'control';

        /** An escape is of a byte written as it is in the normal form. */
        case NeedlessEscape = 'needless_escape';

        /** The bytes a segment decodes to are no UTF-8. */
        case Text = 'text';

        /** A segment decodes to one with a space at an end. */
        case Trimmed = 'trimmed';

        /** A parameter's name is percent-encoded. */
        case EncodedName = 'encoded_name';
    }

    /**
     * A request's target not in the normal form: the first rule it breaks and the byte that breaks
     * it.
     */
    final class TargetError extends InvalidArgumentException implements Problem\Explain, Problem\Refusal
    {
        /** What is wrong. */
        public readonly TargetKind $reason;

        /** The byte the fault is at, the first being 0. */
        public readonly int $at;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): TargetKind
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

    /** Where plain `http` may be sent. */
    enum Plain: string
    {
        /** Nowhere: only `https`. */
        case Refused = 'refused';

        /** To this machine's own loopback address alone: `localhost`, `127.0.0.1` or `[::1]`. */
        case Loopback = 'loopback';

        /** To any host, as the caller allowed. */
        case Allowed = 'allowed';
    }

    /**
     * A URL a credential may be sent below: `https`, or plain `http` where the caller allows it,
     * with a host, and with no login, no fragment, and no query but an endpoint's. It is read byte
     * by byte from the text and kept as written, and a dump shows it without its credentials. Only
     * the extension makes one.
     */
    final class Base
    {
        /**
         * What the secret part of a URL a service led to is named where the caller has no word of
         * its own for it.
         */
        public const string LED = 'a URL the service led to';

        /** Its origin, as `originOf()` writes it. */
        public readonly string $origin;

        private function __construct()
        {
        }

        /**
         * `text` as a base, a root other URLs are below, with no query, plain `http` going where
         * `plain` says.
         *
         * @throws BaseError naming its fault, and never the text
         */
        public static function new(
            #[SensitiveParameter]
            string $text,
            Plain $plain = \lunarlight\http\plain::refused,
        ): Base {
        }

        /** `text` as an endpoint, which may also have a query. */
        public static function endpoint(
            #[SensitiveParameter]
            string $text,
            Plain $plain = Plain::Refused,
        ): Base {
        }

        /**
         * The origin of any `http` or `https` URL, as a browser compares it: the scheme and the
         * host in lower case, no login, and the scheme's own port left out; `null` where it has
         * none.
         */
        public static function originOf(#[SensitiveParameter] string $url): ?string
        {
        }

        /** Whether `url` carries a login, as any reader of it finds one. */
        public static function hasLogin(#[SensitiveParameter] string $url): bool
        {
        }

        /**
         * `url` with its login left out, as it is where it has none, or `null` where the login
         * cannot be left out.
         */
        public static function withoutLogin(#[SensitiveParameter] string $url): ?string
        {
        }

        /**
         * The GraphQL endpoint beside a REST API at `base`, whose version is written as the segment
         * `version`: where the version would be.
         */
        public static function graphqlEndpoint(
            #[SensitiveParameter]
            string $base,
            string $version,
        ): string {
        }

        /**
         * A URL's authority read as its host, as written, and its port, `null` where none is
         * written, as a pair.
         *
         * @return array{string, ?int}
         * @throws AuthorityError of `host` where there is no host or the brackets of an address are
         *                        not closed, and of `port` where what follows the host is no `:`
         *                        and a port
         */
        public static function hostAndPort(#[SensitiveParameter] string $authority): array
        {
        }

        /**
         * A URL a service led to, its origin shown and the rest a secret named `name`, or the whole
         * a secret where it has no origin: a link a service hands over is often signed.
         */
        public static function led(
            #[SensitiveParameter]
            string $url,
            string $name = 'a URL the service led to',
        ): SecretText {
        }

        /**
         * A URL written from the secret `source`, shown by its origin as `led()` shows one, and
         * bound to the hosts `source` is bound to.
         */
        public static function ledFrom(
            Secret $source,
            #[SensitiveParameter]
            string $url,
            string $name = 'a URL the service led to',
        ): SecretText {
        }

        /** The URL, as it was written. */
        public function url(): string
        {
        }

        /** Its path, as it was written: empty where it has none. */
        public function path(): string
        {
        }

        /** Its query, as it was written, or `null`. */
        public function query(): ?string
        {
        }

        /** Whether it is plain `http`. */
        public function isPlain(): bool
        {
        }

        /** Whether it is an origin alone: a path of at most `/`, and no query. */
        public function isOrigin(): bool
        {
        }

        /**
         * Whether `url` is below it, where its credential may go: of the same origin, with no
         * login, and a path that is its own and then a `/` and more, compared as it is written, so
         * one a client would send otherwise is below none.
         */
        public function holds(#[SensitiveParameter] string $url): bool
        {
        }

        /**
         * What a dump shows of it: its URL without its credentials.
         *
         * @return array{url: string}
         */
        public function __debugInfo(): array
        {
        }
    }

    /** Why a URL is no base a credential may be sent below. */
    enum BaseFault: string
    {
        /** A byte is a control, a space or past ASCII. */
        case Character = 'character';

        /** Its host is past ASCII, to be written in its ASCII form (`xn--`). */
        case HostNotAscii = 'host_not_ascii';

        /** The scheme is neither `https` nor `http`. */
        case Scheme = 'scheme';

        /** It is plain `http` where that is not allowed. */
        case Plain = 'plain';

        /** It carries a login. */
        case Login = 'login';

        /** It has no host, or one that cannot be read. */
        case Host = 'host';

        /** It has a query where none is taken. */
        case Query = 'query';

        /** It has a fragment. */
        case Fragment = 'fragment';
    }

    /** A URL that is no base: its fault, and never the URL. */
    final class BaseError extends InvalidArgumentException implements Problem\Explain, Problem\Refusal
    {
        /** What is wrong. */
        public readonly BaseFault $reason;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): BaseFault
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

    /** Why a URL's authority is no host and port. */
    enum AuthorityFault: string
    {
        /** The host is empty or cannot be read. */
        case Host = 'host';

        /** The port is no number a port is. */
        case Port = 'port';
    }

    /** An authority that is no host and port: its fault, and never the authority. */
    final class AuthorityError extends InvalidArgumentException implements Problem\Explain, Problem\Refusal
    {
        /** What is wrong. */
        public readonly AuthorityFault $reason;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): AuthorityFault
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

    /**
     * An idempotency key: printable ASCII and spaces, at most 255 bytes. It names an attempt and
     * authorises nothing, so it is shown. Only the extension makes one.
     */
    final class IdempotencyKey
    {
        /** The header a key is carried in. */
        public const string HEADER = 'Idempotency-Key';

        /** The most bytes of a key. */
        public const int MOST_BYTES = 255;

        /** The key. */
        public readonly string $key;

        private function __construct()
        {
        }

        /**
         * `key`, where it is one.
         *
         * @throws IdempotencyKeyError of `empty`, `too_long` or `character`, at the byte of the
         *                             fault
         */
        public static function of(#[SensitiveParameter] string $key): IdempotencyKey
        {
        }

        /**
         * The key sixteen drawn bytes make, written as a UUID of version 4, such as
         * `random_bytes(16)` draws.
         *
         * @throws ValueError where `bytes` is not sixteen bytes
         */
        public static function fromRandom(string $bytes): IdempotencyKey
        {
        }

        /**
         * The key a service reads from `headers`, bare or quoted, or `null` where it reads none.
         */
        public static function read(Headers $headers): ?IdempotencyKey
        {
        }
    }

    /** Why a text is no idempotency key. */
    enum IdempotencyKeyKind: string
    {
        /** It is empty. */
        case Empty = 'empty';

        /** It is longer than 255 bytes. */
        case TooLong = 'too_long';

        /** A byte is neither printable ASCII nor a space. */
        case Character = 'character';
    }

    /** A text that is no idempotency key: why, and the byte of the fault. */
    final class IdempotencyKeyError extends InvalidArgumentException implements Problem\Explain, Problem\Refusal
    {
        /** What is wrong. */
        public readonly IdempotencyKeyKind $reason;

        /** The byte the fault is at, the first being 0. */
        public readonly int $at;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): IdempotencyKeyKind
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
