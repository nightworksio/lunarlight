<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Tests;

use Lunarlight\Bytes\Extension;
use Lunarlight\Redact\Checksum;
use Lunarlight\Redact\Shape;

/** A shape the package's own code reads, which is the code the tests of shapes are of. */
final class Own
{
    public static function shape(
        string $name,
        string $pattern,
        ?string $proof = null,
        ?Checksum $checksum = null,
    ): Shape {
        return Extension::without(static fn(): Shape => new Shape($name, $pattern, $proof, $checksum));
    }
}
