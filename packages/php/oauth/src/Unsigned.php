<?php

declare(strict_types=1);

namespace Lunarlight\OAuth;

use Lunarlight\Crypto\Algorithm;
use RuntimeException;

/**
 * Why a {@see Signer} did not sign, by the kind the Rust crate `lunarlight-crypto` names it by.
 *
 * A signer of its own throws it, or anything else; {@see Assertion::sign()} answers either as
 * {@see Reason::Unsigned}, and keeps this kind as {@see Failure::$crypto}.
 */
final class Unsigned extends RuntimeException
{
    /** The key is not of the kind the algorithm takes. */
    public const string WRONG_KEY = 'wrong_key';

    /**
     * The key is of the right kind and is refused: a size or a number in it that no key of its
     * type has, or a private key whose public half is not its own.
     */
    public const string REFUSED = 'refused';

    /** The signer makes no signature of the algorithm. */
    public const string UNSUPPORTED = 'unsupported';

    private function __construct(public readonly string $kind, string $message)
    {
        parent::__construct($message);
    }

    /** That the key is not one `algorithm` signs with. */
    public static function wrongKey(Algorithm $algorithm): self
    {
        return new self(self::WRONG_KEY, "the key is not a key {$algorithm->name()} signs with");
    }

    /** That the key is refused. */
    public static function refused(): self
    {
        return new self(
            self::REFUSED,
            'the key is refused here: its size, or a number in it, is not one this implementation signs with',
        );
    }

    /** That no signature of `algorithm` is made. */
    public static function unsupported(Algorithm $algorithm): self
    {
        return new self(self::UNSUPPORTED, "no signature of {$algorithm->name()} is made here");
    }
}
