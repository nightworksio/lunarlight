<?php

declare(strict_types=1);

namespace Lunarlight\Token;

use SensitiveParameter;

/** What a token is minted for: a purpose, how long it lasts, and a subject where the caller has one. */
final readonly class Mint
{
    public function __construct(
        /** What the token is for, such as `invite`: a token for one purpose never opens another. */
        #[SensitiveParameter]
        public string $purpose,
        /** How many seconds it lasts from the second it is issued, from 1 to {@see Format::MOST_LIFE}. */
        public int $lasts,
        /**
         * What it is about, in the caller's own words, such as the id of the project an invite is
         * to: 1 to {@see Format::MOST_SUBJECT_BYTES} bytes of UTF-8, written into the token where
         * anyone who holds it reads it, so an id and never a secret.
         */
        #[SensitiveParameter]
        public ?string $subject = null,
    ) {}

    /** The same, about `subject`. */
    public function subject(#[SensitiveParameter] string $subject): self
    {
        return new self($this->purpose, $this->lasts, $subject);
    }
}
