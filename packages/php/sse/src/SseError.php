<?php

declare(strict_types=1);

namespace Lunarlight\Sse;

use RuntimeException;

/**
 * Why a stream was not read on, or an event not written. It holds numbers and nothing of the
 * stream, so it may be printed.
 */
final class SseError extends RuntimeException
{
    /** Its reason's name, the word a vector expects, the same in every language. */
    public readonly string $kind;

    /** @internal */
    public function __construct(
        public readonly Reason $reason,
        /** The limit the stream passed, in bytes, or null for a refusal to write. */
        public readonly ?int $limit = null,
    ) {
        $this->kind = $reason->value;
        parent::__construct($reason->says($limit ?? 0));
    }
}
