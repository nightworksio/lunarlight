<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use InvalidArgumentException;

/**
 * Why a text could not be decoded, and the byte it is at: never the text, as a value in a URL may
 * be a credential.
 */
final class PercentError extends InvalidArgumentException
{
    /** The kind's name, the same in every language. */
    public readonly string $kind;

    /** @internal */
    public function __construct(
        public readonly PercentKind $reason,
        /** The byte of the text the fault is at, counted from 0. */
        public readonly int $at,
    ) {
        $this->kind = $reason->value;
        parent::__construct("{$reason->says()}, at byte {$at}");
    }
}
