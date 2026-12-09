<?php

declare(strict_types=1);

namespace Lunarlight\Bytes;

use SensitiveParameter;

/**
 * A reader's refusal of a text at a byte of it: the kind, the sentence that says why with the byte
 * after it, and the byte, counted from 0, and never the text.
 *
 * @internal
 */
abstract class RefusedAt extends Refused
{
    /** The refusal of the kind `kind`, said by `says`, at the byte `at`. */
    protected function __construct(
        string $kind,
        #[SensitiveParameter]
        string $says,
        /** The byte of the text the fault is at, counted from 0. */
        public readonly int $at,
    ) {
        parent::__construct($kind, "{$says}, at byte {$at}");
    }
}
