<?php

declare(strict_types=1);

namespace Lunarlight\OAuth;

/** Why a request cannot be written, or an answer gives nothing to use, by the name it has in every language. */
enum Reason: string
{
    /**
     * A value the caller gave cannot be sent as it is: empty where one is needed, a verifier or a
     * state of characters OAuth does not take, or a parameter given twice.
     */
    case Setting = 'bad_setting';

    /**
     * A URL is not one a credential may be sent to: not `https`, or `http` on another host than
     * this machine's own, with a login, a fragment, or a query where none may be.
     */
    case Url = 'bad_url';

    /**
     * The service answered that it would not: a status that is no success, or a success that holds
     * an error and no token.
     */
    case Refused = 'refused';

    /** The service asked to be asked again later: `429` or `503`. */
    case Busy = 'busy';

    /** The answer is longer than is read, or was dropped for being so. */
    case TooLarge = 'too_large';

    /**
     * The answer is not a JSON object read once, member by member, of the types its specification
     * gives them; or the parameters a browser was sent back with repeat one, or hold no code.
     */
    case Malformed = 'malformed';

    /** The answer succeeded and holds no token that can be sent. */
    case Tokenless = 'tokenless';

    /** The answer names another issuer than the one asked. */
    case Issuer = 'wrong_issuer';

    /** The browser came back with another state than the one it was sent with, or with none. */
    case State = 'wrong_state';

    /** The signer did not sign the assertion. */
    case Unsigned = 'unsigned';

    /** No random bytes could be drawn. */
    case Unrandom = 'unrandom';

    /** What the reason means, as the end of a sentence. */
    public function says(): string
    {
        return match ($this) {
            self::Setting => 'a value given for it cannot be sent as it is',
            self::Url => 'a URL is not one a credential may be sent to',
            self::Refused => 'the service refused',
            self::Busy => 'the service asked to be asked again later',
            self::TooLarge => 'the answer is longer than is read',
            self::Malformed => 'the answer is not written as its specification writes it',
            self::Tokenless => 'the answer holds no token that can be sent',
            self::Issuer => 'the answer names another issuer than the one asked',
            self::State => 'the browser came back with another state than it was sent with',
            self::Unsigned => 'the assertion could not be signed',
            self::Unrandom => 'no random bytes could be drawn',
        };
    }
}
