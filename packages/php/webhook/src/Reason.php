<?php

declare(strict_types=1);

namespace Lunarlight\Webhook;

/** The kind of a refusal, by the name it has in every language. */
enum Reason: string
{
    /** The delivery does not carry what the scheme signs with. */
    case Missing = 'missing';

    /**
     * A header that has one value was sent more than once, so which value counts would depend
     * on who reads it.
     */
    case Repeated = 'repeated';

    /** What the scheme signs with is there, and not in its form. */
    case Malformed = 'malformed';

    /** No key that was given made the signature, or the token is another. */
    case WrongSignature = 'wrong_signature';

    /**
     * The delivery is authentic, and was signed too long ago or too far ahead. A clock that is
     * wrong looks the same as a replay.
     */
    case OutsideTolerance = 'outside_tolerance';

    /** The delivery was accepted before. */
    case Replayed = 'replayed';

    /**
     * Nothing in the delivery says which delivery it is, so whether it was accepted before
     * cannot be known.
     */
    case Unidentified = 'unidentified';

    /** Whether the delivery was accepted before could not be asked or kept. */
    case Unkept = 'unkept';

    /** No key was given to check with. */
    case NoKey = 'no_key';

    /**
     * None of the keys verifies it, and at least one is not written the way the scheme writes a
     * key: a setting to correct.
     */
    case UnusableKey = 'unusable_key';

    /** The delivery names a key that was not given. */
    case UnknownKey = 'unknown_key';

    /** The scheme signs the address the delivery was sent to, and no {@see Sent} was given. */
    case Unaddressed = 'unaddressed';

    /** A token is signed with an algorithm that is not accepted, or that its key is not for. */
    case Algorithm = 'algorithm';

    /** A token was issued by someone else. */
    case WrongIssuer = 'wrong_issuer';

    /** A token was issued for someone else. */
    case WrongAudience = 'wrong_audience';

    /** A token was issued to another account. */
    case WrongAccount = 'wrong_account';

    /** A token was issued for another sign-in than the one it was asked for in: its nonce is another. */
    case WrongNonce = 'wrong_nonce';

    /** A token says the user signed in longer ago than is accepted. */
    case StaleSignIn = 'stale_sign_in';

    /** A claim of a token does not match the pattern it is held to. The claim is named, never its value. */
    case WrongClaim = 'wrong_claim';

    /** @internal {@see Refused} says it. */
    public function message(string $what): string
    {
        return match ($this) {
            self::Missing => "the delivery carries no {$what}",
            self::Repeated => "the delivery carries {$what} more than once",
            self::Malformed => "the delivery's {$what} is not in its form",
            self::WrongSignature => 'no key verifies the delivery',
            self::OutsideTolerance
                => 'the delivery was signed too long ago or too far ahead; check that this clock is right',
            self::Replayed => 'the delivery was accepted before',
            self::Unidentified => 'nothing signed in the delivery says which delivery it is',
            self::Unkept => "whether the delivery was accepted before could not be kept: {$what}",
            self::NoKey => 'there is no key to verify the delivery with',
            self::UnusableKey => 'a key is not written the way this vendor writes its keys',
            self::UnknownKey => 'the delivery names a key that is not known here',
            self::Unaddressed => 'the vendor signs the address it sends to, which was not given',
            self::Algorithm => 'the token is signed with an algorithm that is not accepted',
            self::WrongIssuer => 'the token was issued by someone else',
            self::WrongAudience => 'the token was issued for someone else',
            self::WrongAccount => 'the token was issued to another account',
            self::WrongNonce => 'the token was issued for another sign-in',
            self::StaleSignIn => 'the token says the user signed in longer ago than is accepted',
            self::WrongClaim => "the token carries no accepted value of the claim {$what}",
        };
    }
}
