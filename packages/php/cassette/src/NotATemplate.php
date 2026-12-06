<?php

declare(strict_types=1);

namespace Lunarlight\Cassette;

use InvalidArgumentException;

/**
 * A text that is not a path template, and why, which {@see Matching::path()} refuses.
 *
 * It holds the kind and never the text: a path may carry a token.
 */
final class NotATemplate extends InvalidArgumentException
{
    /** @internal */
    public function __construct(
        /** Why, in `snake_case`: the same word in every language. */
        public readonly string $kind,
        string $reason,
    ) {
        parent::__construct($reason);
    }
}
