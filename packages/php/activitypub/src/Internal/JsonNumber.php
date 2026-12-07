<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\Internal;

/**
 * A number, as it is written: what it means is for the member it is read as.
 *
 * @internal
 */
final readonly class JsonNumber
{
    public function __construct(public string $raw) {}
}
