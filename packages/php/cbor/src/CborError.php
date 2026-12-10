<?php

declare(strict_types=1);

namespace Lunarlight\Cbor;

use Lunarlight\Bytes\Refused;

/**
 * Why bytes are not one CBOR item in CTAP2's canonical form, and the byte, counted from 0, the
 * fault is at. It holds nothing of the bytes, so it may be printed wherever they may not.
 */
final class CborError extends Refused
{
    /** @internal */
    public function __construct(
        /** Why the bytes were refused. */
        public readonly Reason $reason,
        /**
         * The byte the fault is at: the first of the item at fault, or, for bytes that end inside
         * an item's items, where the next was to begin, and for {@see Reason::Trailing} the first
         * after the item. Bytes refused before they are read, {@see Reason::TooLong}, name none.
         */
        public readonly ?int $at = null,
    ) {
        parent::__construct($reason->value, $at === null ? $reason->says() : "{$reason->says()}, at byte {$at}");
    }

    /** Why the bytes were refused. */
    public function reason(): Reason
    {
        return $this->reason;
    }

    /** Its reason's name, in `snake_case`, the same in every language. */
    public function kind(): string
    {
        return $this->kind;
    }
}
