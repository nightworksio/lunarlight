<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Internal;

use SensitiveParameter;

/**
 * What a delivery claims, which nothing has proven yet.
 *
 * @internal
 */
final readonly class Claim
{
    /** @param non-empty-list<string> $signatures the signatures, or the tokens, any one of which is enough */
    public function __construct(
        #[SensitiveParameter]
        public array $signatures,
        /** The time as it was written, which is what was signed. */
        #[SensitiveParameter]
        public string $time,
        /** The time in microseconds. */
        public ?int $at,
        #[SensitiveParameter]
        public ?string $id,
    ) {}
}
