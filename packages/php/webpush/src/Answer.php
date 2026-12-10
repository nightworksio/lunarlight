<?php

declare(strict_types=1);

namespace Lunarlight\WebPush;

use Lunarlight\Http\Response;
use SensitiveParameter;

/**
 * A push service's answer to a push, read: whether it was taken, whether the subscription is gone
 * and is to be dropped, and how long to wait where it asks for that.
 */
final readonly class Answer
{
    private function __construct(
        /** What it says. */
        public AnswerKind $kind,
        /** The status it was answered with. */
        public int $status,
        /**
         * How long the push service asks to be left alone, in seconds, by its `Retry-After`, where it
         * is rate limited or answered another status and says.
         */
        public ?float $retryAfter,
    ) {}

    /** The answer `response`. */
    public static function read(#[SensitiveParameter] Response $response): self
    {
        $status = $response->status;
        $kind = match (true) {
            $status >= 200 && $status <= 299 => AnswerKind::Created,
            $status === 404 || $status === 410 => AnswerKind::Gone,
            $status === 413 => AnswerKind::TooLarge,
            $status === 429 => AnswerKind::RateLimited,
            $status === 401 || $status === 403 => AnswerKind::Unauthorized,
            default => AnswerKind::Other,
        };
        $waits = $kind === AnswerKind::RateLimited || $kind === AnswerKind::Other;

        return new self($kind, $status, $waits ? $response->retryAfter() : null);
    }

    /** Its name, in `snake_case`, the same in every language. */
    public function name(): string
    {
        return $this->kind->value;
    }

    /** Whether the subscription is gone, and is to be dropped. */
    public function isGone(): bool
    {
        return $this->kind === AnswerKind::Gone;
    }
}
