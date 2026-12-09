<?php

declare(strict_types=1);

namespace Lunarlight\Token;

/**
 * What went wrong, by the name it has in every language.
 *
 * The first eight are refusals of a presented token, in the order {@see Keys::read()} asks;
 * {@see Kind::refused()} tells them from the rest, which are the caller's own input and the host's
 * means. None of them holds a part of a token.
 */
enum Kind: string
{
    /** The token is not written as a token is: too long, not eight parts, or a part outside its form. */
    case Malformed = 'malformed';
    /** The token is of a version this does not read. */
    case UnknownVersion = 'unknown_version';
    /** The token names a key id none of the keys has. */
    case UnknownKey = 'unknown_key';
    /** The token's signature is not its key's of what it says. */
    case BadSignature = 'bad_signature';
    /** The token was made for another purpose than the one expected. */
    case WrongPurpose = 'wrong_purpose';
    /** The token is issued later than now and the leeway. */
    case NotYetValid = 'not_yet_valid';
    /** The token expired, the leeway past. */
    case Expired = 'expired';
    /** The token was used before: the caller's store held its hash. */
    case AlreadyUsed = 'already_used';
    /**
     * A key id is not 1 to {@see Format::MOST_NAME_BYTES} of the ASCII letters, digits, `-` and `_`,
     * or is given to two keys.
     */
    case BadKeyId = 'bad_key_id';
    /** A shared key is shorter than {@see Keys::FEWEST_KEY_BYTES}: a key that can be guessed signs anything. */
    case WeakKey = 'weak_key';
    /** An Ed25519 key was asked for, and the key is of another kind. */
    case WrongKey = 'wrong_key';
    /** The purpose asked for is not 1 to {@see Format::MOST_NAME_BYTES} of the ASCII letters, digits, `-` and `_`. */
    case BadPurpose = 'bad_purpose';
    /** How long a token lasts is less than a second, or more than {@see Format::MOST_LIFE}. */
    case BadLasts = 'bad_lasts';
    /** The subject is empty, not UTF-8, or longer than {@see Format::MOST_SUBJECT_BYTES}. */
    case BadSubject = 'bad_subject';
    /**
     * The clock reads a time no token is written at: before 1970, or so late that the token would
     * expire past {@see Format::MOST_SECOND}.
     */
    case BadTime = 'bad_time';
    /** A kept hash is not `sha256:` and 64 lowercase hex digits. */
    case BadHash = 'bad_hash';
    /** The key could not sign with the means this host has. */
    case Crypto = 'crypto';
    /** No random bytes could be drawn for the nonce or the token. */
    case Unrandom = 'unrandom';

    /** What it means, as a sentence without its full stop, word for word what the crate says. */
    public function says(): string
    {
        $names = Format::MOST_NAME_BYTES;

        return match ($this) {
            self::Malformed => 'the token is not written as a token is',
            self::UnknownVersion => 'the token is of a version this does not read',
            self::UnknownKey => 'the token names a key that is not held',
            self::BadSignature => "the token's signature does not hold",
            self::WrongPurpose => 'the token was made for another purpose',
            self::NotYetValid => 'the token is not valid yet',
            self::Expired => 'the token has expired',
            self::AlreadyUsed => 'the token was used before',
            self::BadKeyId => "a key id is not 1 to {$names} ASCII letters, digits, `-` and `_`, or names two keys",
            self::WeakKey => 'a shared key is shorter than the ' . Keys::FEWEST_KEY_BYTES
                . ' bytes a token is signed with',
            self::WrongKey => 'the key is not an Ed25519 key',
            self::BadPurpose => "the purpose is not 1 to {$names} ASCII letters, digits, `-` and `_`",
            self::BadLasts => 'a token lasts from a second to ' . Format::MOST_LIFE . ' seconds',
            self::BadSubject => 'the subject is empty, or longer than ' . Format::MOST_SUBJECT_BYTES . ' bytes',
            self::BadTime => 'the clock reads a time no token is written at',
            self::BadHash => 'a kept hash is not `sha256:` and 64 lowercase hex digits',
            self::Crypto => 'the key could not sign or check the token',
            self::Unrandom => 'no random bytes could be drawn',
        };
    }

    /**
     * Whether it refuses a presented token, which its holder is told of, rather than the caller's
     * own input or a means of the host that failed, which is the application's to fix.
     */
    public function refused(): bool
    {
        return match ($this) {
            self::Malformed, self::UnknownVersion, self::UnknownKey, self::BadSignature, self::WrongPurpose,
            self::NotYetValid, self::Expired, self::AlreadyUsed => true,
            default => false,
        };
    }
}
