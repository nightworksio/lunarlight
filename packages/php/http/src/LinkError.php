<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use InvalidArgumentException;

/**
 * Why the links a response points onward with could not be read. It holds the fault and never the
 * field: the field holds the targets, and a target may be signed.
 */
final class LinkError extends InvalidArgumentException
{
    /** The fault's name, the same in every language. */
    public readonly string $kind;

    /** @internal */
    public function __construct(public readonly LinkFault $fault)
    {
        $this->kind = $fault->value;
        parent::__construct($fault->says());
    }
}
