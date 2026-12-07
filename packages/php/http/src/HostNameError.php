<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use InvalidArgumentException;

/** Why a text is no host name: the first fault from the left, and the byte it is at. */
final class HostNameError extends InvalidArgumentException
{
    /** The fault's name, the same in every language. */
    public readonly string $kind;

    /** @internal */
    public function __construct(
        public readonly HostNameFault $fault,
        /** The byte the fault is at, counted from 0 in the text's UTF-8. */
        public readonly int $at,
    ) {
        $this->kind = $fault->value;
        parent::__construct("{$fault->says()}, at byte {$at}");
    }
}
