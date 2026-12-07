<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use RuntimeException;

/**
 * That a field is not written as RFC 9651 writes one. `at` is the byte where reading stopped. It
 * never quotes the field: a field may carry a credential.
 */
final class StructuredError extends RuntimeException
{
    /** The reason's name, the same in every language. */
    public readonly string $kind;

    public function __construct(
        public readonly int $at,
    ) {
        parent::__construct("the field is not written as RFC 9651 writes one, at byte {$at}");
        $this->kind = 'malformed';
    }
}
