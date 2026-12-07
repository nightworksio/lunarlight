<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use SensitiveParameter;

/**
 * A value, and what is done to it.
 *
 * @internal
 */
final readonly class Expression
{
    /** @param list<Attribute> $attributes */
    public function __construct(
        public ?Operand $operand,
        public ?Annotation $function,
        #[SensitiveParameter]
        public array $attributes,
        public int $start,
        public int $end,
    ) {}

    /** The same, at another place. */
    public function at(int $start, int $end): self
    {
        return new self($this->operand, $this->function, $this->attributes, $start, $end);
    }
}
