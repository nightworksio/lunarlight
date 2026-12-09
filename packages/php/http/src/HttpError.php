<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use Lunarlight\Secret\Withholder;
use RuntimeException;
use SensitiveParameter;

/**
 * Nothing answered a request, as the Rust crate's `HttpError` says it: never a status code, which
 * is an answer.
 *
 * A client's account of a failure quotes the URL it failed on, so the URL and the account are kept
 * with every credential in them withheld, as they are made, and nothing else is kept.
 */
final class HttpError extends RuntimeException
{
    /** The kind's name, the same in every language. */
    public readonly string $kind;

    /** The URL that was tried, without its credentials. */
    public readonly string $url;

    /** The client's own account of why, without any credential it quoted. */
    public readonly string $reason;

    /**
     * The request to `url` went unanswered, as `unanswered` says, for the `reason` the client gives,
     * after `attempts` in all.
     */
    public function __construct(
        public readonly Unanswered $unanswered,
        #[SensitiveParameter]
        string $url,
        #[SensitiveParameter]
        string $reason,
        /** How many times it was tried, the first included. */
        public readonly int $attempts = 1,
    ) {
        $withholder = Withholder::standard();
        $this->kind = $unanswered->value;
        $this->url = $withholder->withoutCredentials($url);
        $this->reason = $withholder->withheldText($reason);
        parent::__construct("{$this->url} {$unanswered->says()}: {$this->reason}");
    }

    /** The same failure, after `attempts` in all: for what asks again before it gives up. */
    public function after(int $attempts): self
    {
        return new self($this->unanswered, $this->url, $this->reason, $attempts);
    }

    /** Whether a connection was made before it failed, as {@see Unanswered::connected()} says. */
    public function connected(): bool
    {
        return $this->unanswered->connected();
    }
}
