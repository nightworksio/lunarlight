<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use Lunarlight\Bytes\Refused;

/**
 * Why a text is no {@see Base}. It holds the fault and never the text: a text that is no base may
 * hold a login, and a login is a credential.
 */
final class BaseError extends Refused
{
    /** @internal */
    public function __construct(public readonly BaseFault $fault)
    {
        parent::__construct($fault->value, $fault->says());
    }
}
