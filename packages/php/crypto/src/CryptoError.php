<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use RuntimeException;
use SensitiveParameter;

/**
 * Why an implementation of the ports could not do what it was asked, as Rust's `CryptoError`
 * says it. It names the secret the key was read from, where it has one, and never quotes a key.
 */
final class CryptoError extends RuntimeException
{
    /** The failure's name, in `snake_case`, the word a vector expects. */
    public readonly string $kind;

    public function __construct(
        public readonly Failure $failure,
        /** The name of the secret the key was read from, where it has one. */
        #[SensitiveParameter]
        public readonly ?string $secretName = null,
    ) {
        $this->kind = $failure->value;
        parent::__construct($failure->says($secretName === null ? 'the key' : "the key {$secretName}"));
    }
}
