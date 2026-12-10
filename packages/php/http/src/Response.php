<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use Lunarlight\Http\Internal\RateLimit;
use SensitiveParameter;
use SensitiveParameterValue;

/**
 * What a request came to, as the caller's client received it: the status, the headers in the
 * order they arrived, and the body, or null where it was longer than the client reads.
 *
 * Nothing here sends a request, so a package that asks a service hands the caller a request and
 * takes this back. A dump shows the headers by their count and the body by its length alone,
 * because a service that issues a credential issues it there: both are held in a
 * `SensitiveParameterValue` and read through {@see Response::headers()} and
 * {@see Response::body()}, so neither `var_export`, a cast to an array nor `json_encode` reads
 * them, and a response is not serialised.
 */
final readonly class Response
{
    /** Each header's name and value, in the order they arrived, out of every dump's reach. */
    private SensitiveParameterValue $headers;

    /** The body, or null where it was longer than the client reads, out of every dump's reach. */
    private SensitiveParameterValue $body;

    /**
     * @param list<array{string, string}> $headers each name and value, in the order they arrived
     */
    public function __construct(
        public int $status,
        #[SensitiveParameter]
        array $headers,
        #[SensitiveParameter]
        ?string $body,
    ) {
        $this->headers = new SensitiveParameterValue($headers);
        $this->body = new SensitiveParameterValue($body);
    }

    /**
     * Each header's name and value, in the order they arrived.
     *
     * @return list<array{string, string}>
     */
    public function headers(): array
    {
        /** @var list<array{string, string}> */
        return $this->headers->getValue();
    }

    /** The body, or null where it was longer than the client reads. */
    public function body(): ?string
    {
        /** @var ?string */
        return $this->body->getValue();
    }

    /** Whether the status is a success, `2xx`. */
    public function succeeded(): bool
    {
        return $this->status >= 200 && $this->status < 300;
    }

    /** The first value of the header `name`, in any case, where it was sent: {@see Headers::first()}. */
    public function header(string $name): ?string
    {
        return Headers::first($this->headers(), $name);
    }

    /**
     * The body of an answer to a JSON call, for the caller's own JSON reader, as the Rust crate's
     * `Response::json_body` reads it, its `Content-Type` read as `$reading` says. An answer that
     * names no media type is read as JSON.
     *
     * @throws CallError where the status is no success, quoting at most 300 characters of the body,
     *                   withheld; where the body was longer than the request reads; and where it
     *                   names a media type that is not JSON, or none that can be read
     */
    public function jsonBody(MediaReading $reading = MediaReading::Strict): string
    {
        if (!$this->succeeded()) {
            throw new CallError(CallKind::Status, $this->status, $this->body());
        }
        $named = $this->header('content-type');
        if ($named !== null && MediaType::read($named, $reading)?->isJson() !== true) {
            throw new CallError(CallKind::NotJson, $this->status);
        }

        return $this->body() ?? throw new CallError(CallKind::TooLong, $this->status);
    }

    /**
     * The cookies it sets, one for each `Set-Cookie` that reads as one, in the order they were sent,
     * as {@see SetCookie::parse()} reads them.
     *
     * @return list<SetCookie>
     */
    public function cookies(): array
    {
        $cookies = [];
        foreach ($this->headers() as [$name, $value]) {
            $cookie = strcasecmp($name, 'set-cookie') === 0 ? SetCookie::parse($value) : null;
            if ($cookie !== null) {
                $cookies[] = $cookie;
            }
        }

        return $cookies;
    }

    /**
     * What its body is, as its `Content-Type` read as `$reading` says it is: null where it says
     * nothing, or nothing that can be read as a media type.
     */
    public function mediaType(MediaReading $reading = MediaReading::Strict): ?MediaType
    {
        $type = $this->header('content-type');

        return $type === null ? null : MediaType::read($type, $reading);
    }

    /** How long its `Retry-After` asks to wait, in seconds: {@see Headers::retryAfter()}. */
    public function retryAfter(): ?float
    {
        return Headers::retryAfter($this->headers());
    }

    /**
     * Whether it refuses the request for the service's rate limit: a `429`, or a `403` that asks
     * to be retried after a while or says that no request is left.
     *
     * Several services answer a rate limit reached with `403`, the status they also refuse a
     * credential with, and the two call for opposite things: a wait cures the one and never the
     * other. A `403` that says nothing of a wait or of the requests left refuses the credential. A
     * service that says it in its body as well, as GitHub's message does, is read by the caller,
     * who knows the service. The requests left are `RateLimit-Remaining`, or else
     * `X-RateLimit-Remaining`, where it is a count.
     */
    public function rateLimited(): bool
    {
        return match ($this->status) {
            429 => true,
            403 => $this->retryAfter() !== null || RateLimit::noneLeft($this->headers()),
            default => false,
        };
    }

    /**
     * How long to wait before asking again, in seconds, where a rate limit refuses the request: its
     * `Retry-After`, or else how long until the limit resets. Null where it says neither.
     *
     * The reset is the first of `RateLimit-Reset`, `X-RateLimit-Reset-After` and
     * `X-RateLimit-Reset` that can be read: the seconds to wait, or the moment the limit resets, as
     * seconds since 1970, an RFC 3339 timestamp or an HTTP date, measured from the response's
     * `Date`. A count of seconds of a billion or more is a moment, and a smaller one a wait: no
     * service asks for a wait of 31 years, and no reset is due before 2001.
     *
     * The wait is asked for whatever the status: a caller reads it where {@see Response::rateLimited()}
     * says the answer is a refusal for the limit, or where it knows another way that it is.
     */
    public function rateLimitWait(): ?float
    {
        return $this->retryAfter() ?? RateLimit::reset($this->headers());
    }

    /**
     * Every link the response points onward with, in its `Link` fields (RFC 8288), in the order
     * they were written: the fields read as one list, so the bytes and the links are counted
     * across all of them. None where there is no `Link`.
     *
     * Nothing is read of a field that is not whole: a list missing links reads as a shorter list.
     *
     * @return list<Link>
     *
     * @throws LinkError where the fields together are longer or hold more links than are read, or
     *                   are not written as RFC 8288 says
     */
    public function links(): array
    {
        $links = [];
        $length = 0;
        foreach ($this->headers() as [$name, $value]) {
            if (strcasecmp($name, 'link') !== 0) {
                continue;
            }
            $length += \strlen($value);
            if ($length > Link::MOST_BYTES) {
                throw new LinkError(LinkFault::TooLong);
            }
            $links = [...$links, ...Link::parse($value)];
            if (\count($links) > Link::MOST_LINKS) {
                throw new LinkError(LinkFault::TooMany);
            }
        }

        return $links;
    }

    /** @return array{status: int, headers: int, body: string} */
    public function __debugInfo(): array
    {
        $body = $this->body();

        return [
            'status' => $this->status,
            'headers' => \count($this->headers()),
            'body' => $body === null ? 'longer than was read' : \strlen($body) . ' bytes',
        ];
    }
}
