<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use InvalidArgumentException;

/**
 * Why a text is no {@see Base}. It holds the fault and never the text: a text that is no base may
 * hold a login, and a login is a credential.
 */
final class BaseError extends InvalidArgumentException
{
    /** The fault's name, the same in every language. */
    public readonly string $kind;

    /** @internal */
    public function __construct(public readonly BaseFault $fault)
    {
        $this->kind = $fault->value;
        parent::__construct($fault->says());
    }
}
