<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

use SensitiveParameter;

/**
 * A member of a mapping: its key, where the key starts, and its value.
 *
 * @internal
 */
final readonly class Member
{
    public function __construct(#[SensitiveParameter] public string $name, public int $at, public Stored $value) {}
}
