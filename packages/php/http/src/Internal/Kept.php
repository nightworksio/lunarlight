<?php

declare(strict_types=1);

namespace Lunarlight\Http\Internal;

use Lunarlight\Secret\Secret;
use SensitiveParameter;

/**
 * One cookie a {@see \Lunarlight\Http\Jar} holds: what it is counted by, where it goes, until when
 * in microseconds since 1970, and when it was made and last used, as counts.
 *
 * @internal
 */
final class Kept
{
    public function __construct(
        #[SensitiveParameter]
        public readonly string $key,
        public readonly string $name,
        public readonly Secret $value,
        #[SensitiveParameter]
        public readonly string $domain,
        public readonly bool $hostOnly,
        #[SensitiveParameter]
        public readonly string $path,
        public readonly bool $secure,
        public readonly ?int $expires,
        public readonly int $created,
        public int $used,
    ) {}

    /** Whether it was used before `other`, or used at once and made before it. */
    public function before(self $other): bool
    {
        return [$this->used, $this->created] < [$other->used, $other->created];
    }
}
