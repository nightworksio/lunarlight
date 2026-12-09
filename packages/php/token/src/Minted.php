<?php

declare(strict_types=1);

namespace Lunarlight\Token;

use DateTimeImmutable;

/**
 * A token that was minted, with what its owner keeps of it.
 *
 * The token goes into the link, and {@see Minted::$hash} into the store where the token is to be
 * used once or revoked: the store never holds the token. Dumped, it shows the token's redaction.
 */
final readonly class Minted
{
    /** @internal */
    public function __construct(
        /** The token, to write into the link it is sent in. */
        public Token $token,
        /** The hash its owner keeps in its place. */
        public Hash $hash,
        /** The second it was issued at, in UTC. */
        public DateTimeImmutable $issued,
        /** The second it expires at, in UTC. */
        public DateTimeImmutable $expires,
    ) {}
}
