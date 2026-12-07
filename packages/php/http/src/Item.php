<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use SensitiveParameter;

/** An item of a structured field: a bare item with its parameters. */
final readonly class Item
{
    /** @param array<string, Bare> $parameters by their keys, in the order each was first written */
    public function __construct(
        public Bare $bare,
        #[SensitiveParameter]
        public array $parameters = [],
    ) {}
}
