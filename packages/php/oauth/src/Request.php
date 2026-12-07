<?php

declare(strict_types=1);

namespace Lunarlight\OAuth;

use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use SensitiveParameter;

/**
 * A request to send, as a value: nothing here sends it, so the caller hands it to its own client.
 *
 * A header that carries a credential is a {@see SecretText}, and a body a {@see Secret}, so a dump
 * of a request shows neither. The client reads at most {@see Request::$mostBytes} of the answer,
 * and hands over a {@see \Lunarlight\Http\Response} without its body where the answer is longer.
 */
final readonly class Request
{
    /**
     * @param list<array{string, SecretText}> $headers each name and value, in the order they are sent
     */
    public function __construct(
        /** `GET` or `POST`. */
        #[SensitiveParameter]
        public string $method,
        #[SensitiveParameter]
        public string $url,
        #[SensitiveParameter]
        public array $headers,
        /** The body, where it has one: a form, which carries credentials. */
        public ?Secret $body,
        /** The most bytes of the answer that are read. */
        public int $mostBytes,
    ) {}
}
