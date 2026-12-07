<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat;

use RuntimeException;

/** A `Plural-Forms` expression that has no value for a count. gettext then takes the first form. */
final class Unevaluable extends RuntimeException
{
    /**
     * @internal
     *
     * @param string $kind why, by the name it has in every language: `division_by_zero` or `too_deep`
     */
    public function __construct(string $message, public readonly string $kind)
    {
        parent::__construct($message);
    }
}
