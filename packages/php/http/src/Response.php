<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use Lunarlight\Http\Internal\RateLimit;
use SensitiveParameter;

/**
 * What a request came to, as the caller's client received it: the status, the headers in the
 * order they arrived, and the body, or null where it was longer than the client reads.
 *
 * Nothing here sends a request, so a package that asks a service hands the caller a request and
 * takes this back. A dump shows the headers by their count and the body by its length alone,
 * because a service that issues a credential issues it there.
 */
final readonly class Response
{
    /**
     * @param list<array{string, string}> $headers each name and value, in the order they arrived
     */
    public function __construct(
        public int $status,
        #[SensitiveParameter]
        public array $headers,
        #[SensitiveParameter]
        public ?string $body,
    ) {}

    /** Whether the status is a success, `2xx`. */
    public function succeeded(): bool
    {
        return $this->status >= 200 && $this->status < 300;
    }

    /** The first value of the header `name`, in any case, where it was sent: {@see Headers::first()}. */
    public function header(string $name): ?string
    {
        return Headers::first($this->headers, $name);
    }

    /** How long its `Retry-After` asks to wait, in seconds: {@see Headers::retryAfter()}. */
    public function retryAfter(): ?float
    {
        return Headers::retryAfter($this->headers);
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
            403 => $this->retryAfter() !== null || RateLimit::noneLeft($this->headers),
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
        return $this->retryAfter() ?? RateLimit::reset($this->headers);
    }

    /** @return array{status: int, headers: int, body: string} */
    public function __debugInfo(): array
    {
        return [
            'status' => $this->status,
            'headers' => \count($this->headers),
            'body' => $this->body === null ? 'longer than was read' : \strlen($this->body) . ' bytes',
        ];
    }
}
