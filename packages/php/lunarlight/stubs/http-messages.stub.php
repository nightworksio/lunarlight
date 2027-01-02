<?php

// The classes ext-lunarlight registers for `http`'s requests and responses, under `Lunarlight\Http\`,
// as PHP declares them, for an analysis and for an editor: a request and a response as values, what
// a client reads of a response, a call to a JSON API, the next page of a listing, the part a range
// asked for, and the error of a request nothing answered. A URL, a header and a body may each carry
// a credential, so each is behind a method and handed over as a `SecretText` or a `Secret`; a plain
// value is a `readonly` property, which the extension serves by a getter. It is never loaded: the
// extension defines these classes. The extension's `tests/StubTest.php` holds each class, property
// and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Http {
    use DateTimeImmutable;
    use DateTimeInterface;
    use Lunarlight\Problem;
    use Lunarlight\Secret\Carried;
    use Lunarlight\Secret\Misdirected;
    use Lunarlight\Secret\Secret;
    use Lunarlight\Secret\SecretText;
    use RuntimeException;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /**
     * One request, as a value, before any client sees it: what it does, to which URL, with which
     * headers and body, and how much of its answer is read. A header given that cannot be written
     * as one header is not held, and `unsendable()` says why: no client sends it. Each change
     * answers a new request. A dump shows its method, its URL withheld, the names of its headers
     * and its body's length, and the name and the hosts of each bound secret its body carries.
     */
    final class Request
    {
        /** The most bytes of an answer's body a request reads where nothing says otherwise: 32 MiB. */
        public const int MOST = 33554432;

        /** What it does to the resource. */
        public readonly Method $method;

        /** The most bytes of its answer's body it asked to read, or `null` where it asked for no ceiling. */
        public readonly ?int $most;

        /** Whether its body carries a secret, and is shown by its length alone even where bodies are shown. */
        public readonly bool $sealed;

        /** Whether sending it again changes nothing, though its method is not `GET` or `HEAD`. */
        public readonly bool $repeatable;

        /**
         * A request `method` to `url`, with no headers and no body. A text is held as plain: a token
         * in one is withheld where the request is shown, and one handed over as a `Secret` is never
         * shown.
         *
         * @throws TypeError where `url` is neither a text, a `Secret` nor a `SecretText`
         */
        public function __construct(Method $method, #[SensitiveParameter] string|Secret|SecretText $url)
        {
        }

        /** Its URL. */
        public function url(): SecretText
        {
        }

        /** Its headers, in order. */
        public function headers(): Headers
        {
        }

        /** Its body, empty where it has none, as a `Secret`: a body may carry a credential. */
        public function payload(): Secret
        {
        }

        /**
         * The same request with the header `name` added, as `Headers::with()` adds it.
         *
         * @throws TypeError where `value` is neither a text, a `Secret` nor a `SecretText`
         */
        public function header(string $name, #[SensitiveParameter] string|Secret|SecretText $value): Request
        {
        }

        /**
         * The same request with the header `name` set to `value` alone, as `Headers::replacing()`
         * sets it.
         *
         * @throws TypeError where `value` is neither a text, a `Secret` nor a `SecretText`
         */
        public function replacing(string $name, #[SensitiveParameter] string|Secret|SecretText $value): Request
        {
        }

        /** The same request carrying `token` as its bearer token. */
        public function bearer(Credential $token): Request
        {
        }

        /** The same request asking for a body of the media type `kind`, by its `Accept`. */
        public function accepting(string $kind): Request
        {
        }

        /** The same request saying who sends it, by its `User-Agent`. */
        public function identified(string $agent): Request
        {
        }

        /**
         * The same request, asking only for what changed since `etag` and `lastModified`, each
         * where an earlier answer gave it and a header can carry it back.
         */
        public function conditional(?string $etag = null, ?string $lastModified = null): Request
        {
        }

        /**
         * The same request with `body`: a text, sent and shown as it is, or a `Secret`, sent as it
         * is and shown by its length alone. A `Secret` bound to hosts holds the request to them.
         *
         * @throws TypeError where `body` is neither
         */
        public function body(#[SensitiveParameter] string|Secret $body): Request
        {
        }

        /**
         * The same request with `body` as its sealed body, keeping the name and the hosts of each
         * bound secret in it beside the bytes: the one way a secret bound to hosts reaches a body
         * and still holds the request to them.
         */
        public function sealedFrom(SecretText $body): Request
        {
        }

        /** @return list<Carried> what it keeps of each bound secret its body was written from */
        public function carries(): array
        {
        }

        /**
         * The first bound secret it carries that may not be sent to its own URL, and the host, or
         * `null` where each may: the secrets of its URL, then of its headers, then of its body.
         */
        public function misdirected(): ?Misdirected
        {
        }

        /**
         * The first bound secret it carries that may not be sent to `url`, and the host, or `null`
         * where each may: what follows a redirect asks it of the URL the redirect leads to.
         *
         * @throws TypeError where `url` is neither a text, a `Secret` nor a `SecretText`
         */
        public function misdirectedTo(#[SensitiveParameter] string|Secret|SecretText $url): ?Misdirected
        {
        }

        /**
         * The same request sending `body`, which is JSON, saying so by its `Content-Type` and asking
         * for JSON back by its `Accept`.
         */
        public function json(#[SensitiveParameter] string $body): Request
        {
        }

        /**
         * The same request reading at most `bytes` of its answer's body.
         *
         * @throws ValueError where `bytes` is below zero
         */
        public function atMost(int $bytes): Request
        {
        }

        /**
         * The same request reading no more than `bytes` of its answer's body, nor more than the
         * ceiling it asked for: for a policy, which only narrows what the caller asked for.
         *
         * @throws ValueError where `bytes` is below zero
         */
        public function within(int $bytes): Request
        {
        }

        /** The most bytes of its answer's body it reads: its ceiling, or `MOST` where it asked for none. */
        public function reads(): int
        {
        }

        /** The same request, said to change nothing when it is sent again. */
        public function repeatable(): Request
        {
        }

        /** The same request carrying `key` as its `Idempotency-Key`, and said to be repeatable. */
        public function idempotent(IdempotencyKey $key): Request
        {
        }

        /**
         * Whether it may be sent again where it failed in a way that may pass: a `GET` or a `HEAD`,
         * or one said to be repeatable.
         */
        public function repeats(): bool
        {
        }

        /**
         * Why no client sends it, as the `HttpError` every client answers it with, or `null` where
         * one may: of `unsendable` for a header that cannot be written, and of `refused`, holding
         * the refusal, for a bound secret its URL would take elsewhere.
         */
        public function unsendable(): ?HttpError
        {
        }

        /**
         * The request as HTTP writes it, each secret redacted, its URL without its credentials and
         * its body shown by its length. Where `withBody` says so it shows the URL's query, and the
         * body in full unless it is sealed: for a dry run, and not for a log.
         */
        public function shown(bool $withBody = false): string
        {
        }

        /**
         * What a dump shows of it.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array
        {
        }
    }

    /**
     * One response, as a value: its status, whatever it was, its headers in the order they
     * arrived, and its body, or none where it was longer than was read. A refusal is still an
     * answer. A wait is in whole milliseconds, the most PHP's integer holds past it. A dump shows
     * its status, the names of its headers and its body's length.
     */
    final class Response
    {
        /** The status code. */
        public readonly int $status;

        /** The most bytes of its body that were read, or `null` where it was read within no limit. */
        public readonly ?int $most;

        /**
         * The response `status`, with `headers` and `body`, empty where it is left out, read within
         * `most` bytes of it where that is given. A body that is `null` was longer than was read,
         * and `most` names the limit that held: what an adapter whose client stopped reading hands
         * over.
         *
         * @throws ValueError where `status` is no status of three digits or `most` is below zero
         * @throws TypeError where `body` is neither a text, a `Secret` nor `null`
         */
        public function __construct(
            int $status,
            ?Headers $headers = null,
            #[SensitiveParameter]
            string|Secret|null $body = '',
            ?int $most = null,
        ) {
        }

        /** Its headers, in the order they arrived. */
        public function headers(): Headers
        {
        }

        /** Its body, as a `Secret`, or `null` where it was longer than was read. */
        public function body(): ?Secret
        {
        }

        /**
         * The same response read within `most` bytes of its body: without its body where that is
         * longer.
         *
         * @throws ValueError where `most` is below zero
         */
        public function within(int $most): Response
        {
        }

        /** Whether the status is a success, `2xx`. */
        public function succeeded(): bool
        {
        }

        /**
         * The length its body is announced as by its `Content-Length`, as its decimal digits, or
         * `null` where none is: a status with no content, a coded body, or a length that cannot be
         * read.
         */
        public function announcedLength(): ?string
        {
        }

        /**
         * The cookies it sets, one for each `Set-Cookie` that reads as one.
         *
         * @return list<SetCookie>
         */
        public function cookies(): array
        {
        }

        /** What its body is, as its `Content-Type` read as `reading` says, or `null`. */
        public function mediaType(MediaReading $reading = MediaReading::Strict): ?MediaType
        {
        }

        /** When it was sent, as its `Date` names it, or `null`. */
        public function date(): ?DateTimeImmutable
        {
        }

        /** When what was asked for is to stop answering, as its `Sunset` names it, or `null`. */
        public function sunset(): ?DateTimeImmutable
        {
        }

        /** When what was asked for was or will be deprecated, as its `Deprecation` names it, or `null`. */
        public function deprecation(): ?DateTimeImmutable
        {
        }

        /** How long its `Retry-After` asks to wait, in milliseconds, or `null`. */
        public function retryAfter(): ?int
        {
        }

        /**
         * How long until the service's rate limit lets another request through, in milliseconds,
         * as its rate-limit fields say, or `null`.
         */
        public function rateLimitReset(): ?int
        {
        }

        /** How many more requests the rate limit lets through before it resets, or `null`. */
        public function rateLimitRemaining(): ?int
        {
        }

        /**
         * Whether it refuses the request for the service's rate limit: a `429`, or a `403` that asks
         * for a wait or says none is left.
         */
        public function rateLimited(): bool
        {
        }

        /**
         * The kind of refusal it is, by its status and headers alone, or `null` where it succeeded:
         * what a client of a service falls back on where the service's own words name no kind it
         * knows.
         */
        public function refusal(): ?Refusal
        {
        }

        /**
         * How long to wait before asking again for a rate limit, in milliseconds: its
         * `Retry-After`, or else until the limit resets, or `null` where it says neither.
         */
        public function rateLimitWait(): ?int
        {
        }

        /**
         * The milliseconds from its `Date` to `at`, where `at` is not before it: a wait by the
         * server's own clock.
         *
         * @throws TypeError where `at` is no date
         */
        public function until(DateTimeInterface $at): ?int
        {
        }

        /**
         * Each link of its `Link` fields, read strictly, in order.
         *
         * @return list<Link>
         * @throws LinkError where the fields are refused
         */
        public function links(): array
        {
        }

        /**
         * As `links()`, but each link that cannot be read is passed over.
         *
         * @return list<Link>
         * @throws LinkError of `too_long` or `too_many`
         */
        public function linksLenient(): array
        {
        }

        /**
         * Each link of its `Link` fields read as written, its target unchecked.
         *
         * @return list<WrittenLink>
         * @throws LinkError as `links()`
         */
        public function linksAsWritten(): array
        {
        }

        /**
         * The next page of the listing this response is a page of, as its first `next` link names
         * it, resolved against `page`, the URL it was asked at, and held to its origin. `null` where
         * no link is `next`.
         *
         * @throws NextPageError where the links cannot be read or the next page is elsewhere
         */
        public function nextPage(#[SensitiveParameter] string $page): ?SecretText
        {
        }

        /**
         * The next page, its links read as written, for a caller that judges a target itself: a
         * `next` link not taken is handed back with why. `null` where no link is `next`.
         *
         * @throws LinkError where the fields are longer or hold more links than are read
         */
        public function nextPageAsWritten(#[SensitiveParameter] string $page): ?NextPage
        {
        }

        /**
         * The body of an answer to a JSON call, as a `Secret`, for the caller's own JSON reader. An
         * answer that names no type is read as JSON.
         *
         * @throws CallError of `status`, `too_long` or `not_json`
         */
        public function jsonBody(MediaReading $reading = MediaReading::Strict): Secret
        {
        }

        /**
         * The part that came back, held to `asked`, the one range the request asked for, or `null`
         * where the whole came back as the whole was asked for, with `asked` left out.
         *
         * @throws PartError where what came back is not what was asked for
         */
        public function received(?ByteRange $asked = null): ?ContentRange
        {
        }

        /**
         * What a dump shows of it.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array
        {
        }
    }

    /** Why the next page a response names, read as written, is not taken. */
    enum Untaken: string
    {
        /** Its target is no URI reference, which no client sends as it is. */
        case Unreadable = 'unreadable';

        /** It is at another origin than the page that names it, or at none. */
        case Elsewhere = 'elsewhere';
    }

    /**
     * The next page a response names, its links read as written: its URL, held as a secret but for
     * its origin, or the `next` link as written and why it is not taken. Only the extension makes
     * one.
     */
    final class NextPage
    {
        /** Why the link is not taken, or `null` where it is. */
        public readonly ?Untaken $untaken;

        /** The origin a link not taken leads to, where it is elsewhere and at one. */
        public readonly ?string $origin;

        private function __construct()
        {
        }

        /** The next page's URL, or `null` where the link is not taken. */
        public function url(): ?SecretText
        {
        }

        /** The `next` link as it was written, or `null` where it is taken. */
        public function link(): ?WrittenLink
        {
        }

        /**
         * What a dump shows of it: why it is not taken and its origin.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array
        {
        }
    }

    /** Why the next page a response names is not followed. */
    enum NextPageFault: string
    {
        /** The `Link` fields are longer than are read together. */
        case TooLong = 'too_long';

        /** They hold more links, or a link more parameters, than are read. */
        case TooMany = 'too_many';

        /** They are not written as RFC 8288 writes them. */
        case Malformed = 'malformed';

        /** The next page is at another origin than the page that names it, or at none. */
        case Elsewhere = 'elsewhere';
    }

    /** The next page a response names, not followed: why, and the origin it is at where it has one. */
    final class NextPageError extends RuntimeException implements Problem\Explain, Problem\Refusal
    {
        /** What is wrong. */
        public readonly NextPageFault $reason;

        /** The origin the next page is at, where it is elsewhere and at one. */
        public readonly ?string $origin;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): NextPageFault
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

    /** Why the answer to a JSON call is not the JSON it should be. */
    enum CallKind: string
    {
        /** The status is no success. */
        case Status = 'status';

        /** The body was longer than the most bytes of it that were read. */
        case TooLong = 'too_long';

        /** The answer names a media type that is not JSON. */
        case NotJson = 'not_json';
    }

    /**
     * The answer to a JSON call is not the JSON it should be: why, the status it came with, for a
     * refusal what the service said, withheld, and for an answer too long the most bytes read.
     */
    final class CallError extends RuntimeException implements Problem\Explain, Problem\Refusal
    {
        /** The most characters of a refusal's body that it quotes. */
        public const int MOST_SAID = 300;

        /** What is wrong. */
        public readonly CallKind $reason;

        /** The status the answer came with. */
        public readonly int $status;

        /** What a refusal's body said, withheld and at most `MOST_SAID` characters, or `null`. */
        public readonly ?string $said;

        /** For `too_long`, the most bytes of the body that were read, or `null`. */
        public readonly ?int $most;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): CallKind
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

    /** What came back that is not the part asked for. */
    enum PartKind: string
    {
        /** A part came back where the whole was asked for. */
        case Partial = 'partial';

        /** The whole came back where a part was asked for. */
        case Whole = 'whole';

        /** The part asked for is not in the whole: a `416`. */
        case Unsatisfiable = 'unsatisfiable';

        /** The status is neither the whole, a part nor a `416`. */
        case Status = 'status';

        /** A part came back without one `Content-Range` that names it. */
        case ContentRange = 'content_range';

        /** The part that came back is not the one asked for. */
        case OtherPart = 'other_part';
    }

    /** What came back, held to the range a request asked for, that is not what was asked. */
    final class PartError extends RuntimeException implements Problem\Explain, Problem\Refusal
    {
        /** What is wrong. */
        public readonly PartKind $reason;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): PartKind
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

    /** The kind of refusal a service's answer is, by its status and headers alone. */
    enum Refusal: string
    {
        /** `401`, or a `403` that asks for no wait and leaves requests. */
        case Unauthorized = 'unauthorized';

        /** `402`: the account has spent what it may. */
        case Quota = 'quota';

        /** `429`, or a `403` that asks for a wait or says no request is left. */
        case RateLimited = 'rate_limited';

        /** `503`: the service cannot answer now. */
        case Overloaded = 'overloaded';

        /** `413`: the request is larger than the service takes. */
        case TooLarge = 'too_large';

        /** `404` or `410`: what the request names is not there. */
        case Gone = 'gone';

        /** `408`, or a status from `500` on but `501` and `503`. */
        case ServerError = 'server_error';

        /** Any other status that is no success. */
        case Rejected = 'rejected';

        /**
         * Whether a wait may cure it: a rate limit, a service that cannot answer now, or one that
         * failed on its side.
         */
        public function passes(): bool
        {
        }
    }

    /** How far a request got before it went unanswered. */
    enum UnansweredKind: string
    {
        /** It was not sent, as no client sends it as it is written. */
        case Unsendable = 'unsendable';

        /** It was not sent, as it may not reach the host its URL names. */
        case Refused = 'refused';

        /** No connection to the host was made. */
        case Unconnected = 'unconnected';

        /** The connection broke off before an answer was read. */
        case Broken = 'broken';

        /** The host took the connection and did not answer in time. */
        case TimedOut = 'timed_out';

        /** Whether the request provably never left, so one that must not be made twice may be made again. */
        public function unsent(): bool
        {
        }

        /** Whether it was refused before it left, which asking again does not answer. */
        public function refusedBeforeSending(): bool
        {
        }

        /** Whether a connection was made before it failed. */
        public function connected(): bool
        {
        }
    }

    /** Why no connection to a host was made. */
    enum UnconnectedKind: string
    {
        /** The time a connection may take to open passed first. */
        case TimedOut = 'timed_out';

        /** The certificate the host, or a proxy on the way, showed was refused. */
        case Untrusted = 'untrusted';

        /** Anything else, or the client does not tell. */
        case Other = 'other';
    }

    /**
     * Nothing answered a request: how far it got, the URL that was tried and the client's account
     * of why, each without its credentials, and how many times it was tried. A status code is a
     * `Response`, never this. A sender makes one with `of()` where its client says nothing came back.
     */
    final class HttpError extends RuntimeException implements Problem\Explain, Problem\Refusal
    {
        /** How far the request got. */
        public readonly UnansweredKind $unanswered;

        /** The URL that was tried, without its credentials. */
        public readonly string $url;

        /** The client's own account of why, without any credential it quoted. */
        public readonly string $reason;

        /** How many times it was tried, the first among them. */
        public readonly int $attempts;

        /** Whether a connection was made before it failed. */
        public readonly bool $connected;

        private function __construct()
        {
        }

        /**
         * The request to `url` went unanswered as `unanswered` says, for the `reason` the client
         * gives, after `attempts` in all. Each secret of `url` is taken out of the URL, and out of
         * the reason as the URL spells it; what else reads as a credential is withheld.
         *
         * @throws TypeError where `url` is neither a text, a `Secret` nor a `SecretText`
         * @throws ValueError where `attempts` is below zero
         */
        public static function of(
            UnansweredKind $unanswered,
            #[SensitiveParameter]
            string|Secret|SecretText $url,
            #[SensitiveParameter]
            string $reason,
            int $attempts = 1,
        ): HttpError {
        }

        /**
         * No connection to the host of `url` was made, as `why` tells the caller and for the
         * `reason` the client gives, after `attempts` in all. The URL and the reason are withheld
         * as `of()` withholds them.
         *
         * @throws TypeError where `url` is neither a text, a `Secret` nor a `SecretText`
         * @throws ValueError where `attempts` is below zero
         */
        public static function unconnecting(
            #[SensitiveParameter]
            string|Secret|SecretText $url,
            UnconnectedKind $why,
            #[SensitiveParameter]
            string $reason,
            int $attempts = 1,
        ): HttpError {
        }

        /**
         * Why no connection was made, `Other` where the client does not tell, or null for every
         * other failure.
         */
        public function unconnected(): ?UnconnectedKind
        {
        }

        /**
         * The bound secret the request would have taken where it may not go, and the host, or null
         * for every other failure.
         */
        public function misdirected(): ?Misdirected
        {
        }

        /** How far the request got, in `snake_case`: the same in every language. */
        public function kind(): string
        {
        }

        /**
         * The same failure, after `attempts` in all: for what asks again before it gives up.
         *
         * @throws ValueError where `attempts` is below zero
         */
        public function after(int $attempts): HttpError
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
