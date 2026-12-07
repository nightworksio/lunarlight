<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\Internal;

use RuntimeException;

/**
 * Why the JSON reader stopped: `too_deep` or `not_json`.
 *
 * @internal
 */
final class Unread extends RuntimeException
{
    public function __construct(public readonly string $wrong)
    {
        parent::__construct($wrong);
    }
}
