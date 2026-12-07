<?php

declare(strict_types=1);

namespace Lunarlight\Mail;

use Stringable;

/** A recipient by its place in a message's lists, such as `cc[1]`; never by its address. */
final readonly class Position implements Stringable
{
    /** @internal */
    public function __construct(
        /** Its list. */
        public Listed $list,
        /** Its place in the list, from 0. */
        public int $at,
    ) {}

    public function __toString(): string
    {
        return "{$this->list->value}[{$this->at}]";
    }
}
