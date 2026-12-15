<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use DateTimeImmutable;
use Lunarlight\Webhook\Seen;
use SensitiveParameter;

/** A store of the deliveries that were accepted, which remembers them in memory, as long as it lives. */
final class Remembered implements Seen
{
    /** @var array<string, DateTimeImmutable|null> each id, and until when it is remembered */
    private array $until;

    /** A store that remembers `$ids` already, until no time in particular. */
    public function __construct(string ...$ids)
    {
        $this->until = array_fill_keys($ids, null);
    }

    public function insert(#[SensitiveParameter] string $id, DateTimeImmutable $until): bool
    {
        $new = !\array_key_exists($id, $this->until);
        $this->until[$id] ??= $until;

        return $new;
    }

    public function release(#[SensitiveParameter] string $id): void
    {
        unset($this->until[$id]);
    }
}
