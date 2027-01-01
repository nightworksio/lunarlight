<?php

declare(strict_types=1);

namespace Lunarlight\Package\Tests\Support;

use DateTimeImmutable;
use Lunarlight\Webhook\Seen;
use RuntimeException;
use SensitiveParameter;

/** A store of the deliveries that were accepted, in memory, which may be down for either of its calls. */
final class Remembered implements Seen
{
    /** @var array<string, DateTimeImmutable> each id, and until when it is remembered */
    public array $until = [];

    public function __construct(private readonly bool $remembers = true, private readonly bool $forgets = true)
    {
    }

    public function insert(#[SensitiveParameter] string $id, DateTimeImmutable $until): bool
    {
        if (!$this->remembers) {
            throw new RuntimeException('the store is down');
        }
        $new = !\array_key_exists($id, $this->until);
        $this->until[$id] ??= $until;

        return $new;
    }

    public function release(#[SensitiveParameter] string $id): void
    {
        if (!$this->forgets) {
            throw new RuntimeException('the store is down');
        }
        unset($this->until[$id]);
    }
}
