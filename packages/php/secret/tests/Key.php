<?php

declare(strict_types=1);

namespace Lunarlight\Secret\Tests;

use JsonSerializable;
use Lunarlight\Secret\HoldsSecret;
use Lunarlight\Secret\Secret;
use Stringable;

/** A key made from a secret, as the `crypto` package makes one. */
final readonly class Key implements JsonSerializable, Stringable
{
    use HoldsSecret;

    public function __construct(Secret $secret)
    {
        $this->secret = $secret;
    }

    public function secret(): Secret
    {
        return $this->secret;
    }
}
