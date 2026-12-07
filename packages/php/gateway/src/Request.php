<?php

declare(strict_types=1);

namespace Lunarlight\Gateway;

use Lunarlight\Secret\SecretText;
use SensitiveParameter;

/**
 * A request to send, as a value: nothing here sends it, so the caller hands it to its own client
 * and the answer back.
 *
 * Its headers are {@see SecretText}, so the token it carries is not shown where the request is
 * printed. The client reads at most {@see Request::$mostBytes} of the answer, and hands over a
 * {@see \Lunarlight\Http\Response} without its body where the answer is longer.
 */
final readonly class Request
{
    /**
     * @param list<array{string, SecretText}> $headers each name and value, in the order they are sent
     */
    public function __construct(
        /** `POST`. */
        #[SensitiveParameter]
        public string $method,
        #[SensitiveParameter]
        public string $url,
        #[SensitiveParameter]
        public array $headers,
        /** The most bytes of the answer that are read. */
        public int $mostBytes,
    ) {}
}
