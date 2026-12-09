<?php

declare(strict_types=1);

namespace Lunarlight\Token;

use DateTimeImmutable;

/**
 * How a token used once is spent: the key the caller's store writes it under, by one
 * compare-and-set that succeeds only where nothing is there yet, and how long that key is kept.
 *
 * Nothing here reads or writes a store. The key is the token's hash, so the store holds nothing
 * that opens anything, and it is kept until the token would be refused as expired anyway, after
 * which it can go.
 */
final readonly class Spend
{
    /** @internal */
    public function __construct(
        /** The key the store writes, the token's hash. */
        public Hash $hash,
        /** When the store may forget it: the token's expiry and the leeway, in UTC. */
        public DateTimeImmutable $until,
    ) {}
}
