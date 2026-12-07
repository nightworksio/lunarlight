<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

/** What went wrong, by the name it has in every language. */
enum Kind: string
{
    /**
     * An API's base is not the URL of a host over HTTPS, or over plain HTTP where the caller
     * allowed it, with no login, query or fragment.
     */
    case BadUrl = 'bad_url';
    /**
     * A repository's path is not names joined by `/`, as many as its forge takes, none of them
     * empty, `.` or `..`, or it is longer than is read.
     */
    case BadRepository = 'bad_repository';
    /** A tag, a branch or a commit named in a path is empty, `.` or `..`, or longer than is read. */
    case BadName = 'bad_name';
    /** A title, a comment, or a pull request's branch is empty. */
    case Empty = 'empty';
    /** The forge's API cannot do what was asked of it. */
    case Unsupported = 'unsupported';
    /** An answer is not the JSON it should be. */
    case Malformed = 'malformed';
    /** An answer's body is longer than the request reads. */
    case TooLong = 'too_long';
    /** A `Link` of a listing is not written as RFC 8288 says. */
    case BadLink = 'bad_link';
    /** A listing's next page is outside the API it was asked of, where the token would follow it. */
    case Elsewhere = 'elsewhere';
    /** The forge asks for a token: none was given, or the one given was refused. */
    case Unauthorized = 'unauthorized';
    /** The token may not do what was asked. */
    case Forbidden = 'forbidden';
    /** The forge's rate limit was reached. */
    case RateLimited = 'rate_limited';
    /** The forge answered with a status this does not read as an answer. */
    case Answered = 'answered';
    /** Nothing answered, as the caller's client said by an {@see Unanswered}. */
    case Unanswered = 'unanswered';

    /** What it means, as a sentence without its full stop. */
    public function says(): string
    {
        return match ($this) {
            self::BadUrl => 'the API is not the URL of a host over HTTPS, or over HTTP to this machine, on its own',
            self::BadRepository => "the repository's path is not the names its forge takes, joined by `/`",
            self::BadName => 'the tag, branch, commit or number names nothing a forge is asked for',
            self::Empty => 'the title, the comment or the branch is empty',
            self::Unsupported => "the forge's API cannot do what was asked",
            self::Malformed => "the forge's answer is not the JSON it should be",
            self::TooLong => "the forge's answer is longer than is read",
            self::BadLink => "the listing's links are not written as RFC 8288 says",
            self::Elsewhere => "the listing's next page is outside the API it was asked of",
            self::Unauthorized => 'the forge asks for a token that was not given or was refused',
            self::Forbidden => 'the token may not do what was asked',
            self::RateLimited => "the forge's rate limit was reached",
            self::Answered => 'the forge answered with a status that is no answer to what was asked',
            self::Unanswered => 'nothing answered',
        };
    }
}
