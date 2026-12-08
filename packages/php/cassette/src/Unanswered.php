<?php

declare(strict_types=1);

namespace Lunarlight\Cassette;

use RuntimeException;
use SensitiveParameter;
use Throwable;

/**
 * A request that nothing answered, and how far it got, in the words every language uses.
 *
 * An {@see Http} throws it, and the recorder records it as that failure. Any other error is
 * recorded as {@see Failure::Broken}.
 */
final class Unanswered extends RuntimeException
{
    public function __construct(
        public readonly Failure $kind,
        string $reason,
        #[SensitiveParameter]
        ?Throwable $previous = null,
    ) {
        parent::__construct($reason, previous: $previous);
    }
}
