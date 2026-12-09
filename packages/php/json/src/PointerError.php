<?php

declare(strict_types=1);

namespace Lunarlight\Json;

use InvalidArgumentException;

/** Why a text is no JSON Pointer, and where: never the text, as a key may be a credential. */
final class PointerError extends InvalidArgumentException
{
    /** The kind's name, the same in every language. */
    public readonly string $kind;

    /** @internal */
    public function __construct(
        public readonly PointerKind $reason,
        /** The byte of the text the fault is at, counted from 0. */
        public readonly int $at,
    ) {
        $this->kind = $reason->value;
        parent::__construct("{$reason->says()}, at byte {$at}");
    }
}
