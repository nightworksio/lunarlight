<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use SensitiveParameter;

/** An inner list of a structured field: items within parentheses, with the list's own parameters. */
final readonly class InnerList
{
    /**
     * @param list<Item> $items in order
     * @param array<string, Bare> $parameters by their keys, in the order each was first written
     */
    public function __construct(
        #[SensitiveParameter]
        public array $items,
        #[SensitiveParameter]
        public array $parameters = [],
    ) {}
}
