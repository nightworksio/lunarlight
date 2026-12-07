<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

/**
 * How much of a document is read: its bytes, and how deep its arrays and objects nest.
 *
 * By default 256 KiB, 32 deep: far past any actor's document, and small enough that a request
 * naming a hostile document costs its reader little. A document is read whole before any of it is
 * used, so the bytes bound the time and the memory a reading takes.
 */
final readonly class Limits
{
    public function __construct(public int $bytes = 256 * 1024, public int $depth = 32) {}
}
