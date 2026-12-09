<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use Lunarlight\Bytes\Refused;

/**
 * Why the links a response points onward with could not be read. It holds the fault and never the
 * field: the field holds the targets, and a target may be signed.
 */
final class LinkError extends Refused
{
    /** @internal */
    public function __construct(public readonly LinkFault $fault)
    {
        parent::__construct($fault->value, $fault->says());
    }
}
