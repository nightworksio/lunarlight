<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use SensitiveParameter;

/**
 * The flow is done, and this is what it found.
 *
 * @template-covariant T
 *
 * @implements Step<T>
 */
final readonly class Done implements Step
{
    /**
     * @param T $found
     *
     * @internal
     */
    public function __construct(#[SensitiveParameter] public mixed $found) {}
}
