<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use SensitiveParameter;

/** What a change came to: the commit it made on the branch. */
final readonly class Committed
{
    /** @internal */
    public function __construct(#[SensitiveParameter] private string $commit) {}

    /** The sha of the commit it made. */
    public function commit(): string
    {
        return $this->commit;
    }
}
