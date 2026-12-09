<?php

declare(strict_types=1);

namespace Lunarlight\Token;

use DateTimeImmutable;
use SensitiveParameter;

/** What a token that holds says, once its signature, its purpose and its times were checked. */
final readonly class Claims
{
    /** @internal */
    public function __construct(
        /** The id of the key it was signed under. */
        #[SensitiveParameter]
        public string $keyId,
        /** What it is for: the purpose that was expected. */
        #[SensitiveParameter]
        public string $purpose,
        /** The second it was issued at, in UTC. */
        public DateTimeImmutable $issued,
        /** The second it expires at, in UTC. */
        public DateTimeImmutable $expires,
        /** What it is about, in the words of whoever minted it, where they wrote it. */
        #[SensitiveParameter]
        public ?string $subject,
        /** How it is spent, where it is used once. */
        public Spend $spend,
    ) {}

    /** The hash of the token, which its owner kept in its place. */
    public function hash(): Hash
    {
        return $this->spend->hash;
    }

    /**
     * The claims, where the token is used for the first time: `written` is whether the caller's store
     * took {@see Spend::$hash} as the first to write it, by one compare-and-set, never a read and
     * then a write, which two requests at once would both pass.
     *
     * @throws TokenError as `already_used` where it did not
     */
    public function once(bool $written): self
    {
        return $written ? $this : throw new TokenError(Kind::AlreadyUsed);
    }
}
