<?php

declare(strict_types=1);

namespace Lunarlight\Token;

/**
 * The bounds of a token's form, the same in every language.
 *
 * A token is eight parts of URL-safe ASCII joined by `.`:
 * `llt1.<key id>.<purpose>.<issued>.<expires>.<nonce>.<subject>.<signature>`. Every part has one
 * spelling, so a token has one hash: a number has no leading zero, and a base64url part has no
 * padding and no bit set past its last byte. The first part starts with `llt` so that a secret
 * scanner finds a token, and is joined to the key id by a `.`, not a `_`: a key id may start with
 * `_`, and no part holds a `.`.
 */
final class Format
{
    /**
     * The first part of a token of this form, {@see self::VERSION_PREFIX} and the version: the
     * form's, not the package's, which is why it is not named `VERSION`.
     */
    public const string TOKEN_VERSION = 'llt1';

    /**
     * What the first part of a token of any version starts with, before the version's digits:
     * letters no word starts with, so a secret scanner that meets them knows a token is there.
     */
    public const string VERSION_PREFIX = 'llt';

    /**
     * What a token's signature is made over before the token up to its last `.`: a signature made
     * with the same key for another protocol does not pass for a token's.
     */
    public const string LABEL = "lunarlight-token\n";

    /**
     * The most bytes a token is read from. The longest a token of this form can be is 440, with an
     * Ed25519 signature and the longest subject.
     */
    public const int MOST_TOKEN_BYTES = 512;

    /** The most bytes of a key id or a purpose. */
    public const int MOST_NAME_BYTES = 64;

    /** The most bytes of a subject. It travels in an address, so it is kept small: an id, not a record. */
    public const int MOST_SUBJECT_BYTES = 128;

    /**
     * The random bytes of a token's nonce: 128 bits, so no two tokens are alike and a kept hash
     * cannot be guessed back.
     */
    public const int NONCE_BYTES = 16;

    /** The bytes of an HMAC-SHA-256 signature. */
    public const int HMAC_BYTES = 32;

    /** The bytes of an Ed25519 signature. */
    public const int ED25519_BYTES = 64;

    /**
     * The longest a token lasts, in seconds: 400 days, past the thirteen months a consent is asked
     * again after, and short enough that a token is not a password.
     */
    public const int MOST_LIFE = 34_560_000;

    /**
     * The latest second a token is issued or expires at: the most eleven digits write, in the year
     * 5138, so every language holds it exactly and every sum of it and a leeway stays within a
     * 64-bit integer.
     */
    public const int MOST_SECOND = 99_999_999_999;

    private function __construct() {}
}
