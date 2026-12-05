<?php

declare(strict_types=1);

namespace Lunarlight\Webhook;

use DateTimeImmutable;
use SensitiveParameter;

/**
 * Where the deliveries that were accepted are remembered.
 *
 * It is an interface because only the application knows what its processes share: a replay is
 * sent to whichever of them did not see the first.
 */
interface Seen
{
    /**
     * Remembers `id` up to and including `until`, and answers whether it was new.
     *
     * Looking and remembering are one step, such as an insert that a unique key refuses. With two
     * steps, two copies that arrive together are both new. A store that throws refuses the
     * delivery.
     */
    public function insert(#[SensitiveParameter] string $id, DateTimeImmutable $until): bool;
}
