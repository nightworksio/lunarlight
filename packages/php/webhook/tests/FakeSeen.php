<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Tests;

use DateTimeImmutable;
use Lunarlight\Webhook\Seen;
use RuntimeException;

/** A store that remembers in memory, and for how long it was asked to. */
final class FakeSeen implements Seen
{
    /** @var array<string, ?DateTimeImmutable> */
    public array $until = [];

    public bool $fails = false;

    public function __construct(string ...$ids)
    {
        $this->until = array_fill_keys($ids, null);
    }

    public function insert(string $id, DateTimeImmutable $until): bool
    {
        if ($this->fails) {
            throw new RuntimeException('the store is away');
        }
        $new = !\array_key_exists($id, $this->until);
        $this->until[$id] ??= $until;

        return $new;
    }
}
