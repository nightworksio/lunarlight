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
    /**
     * A tag, a branch, a commit or a marker named in a request is empty, `.` or `..`, or longer than
     * is read, or a number asked for is less than none or larger than {@see Repository::MOST_NUMBER}.
     */
    case BadName = 'bad_name';
    /**
     * A file's path is empty, starts or ends with `/`, holds an empty, `.` or `..` name or a NUL, or
     * is longer than {@see Repository::MOST_FILE_PATH}.
     */
    case BadPath = 'bad_path';
    /** A title, a comment, a commit's message, a pull request's branch or a change of files is empty. */
    case Empty = 'empty';
    /** A change names more files than {@see Change::MOST_CHANGED}, or names one twice. */
    case TooMany = 'too_many';
    /** The forge's API cannot do what was asked of it. */
    case Unsupported = 'unsupported';
    /** An answer, or a webhook delivery's body, is not the JSON it should be. */
    case Malformed = 'malformed';
    /** An answer's body is longer than the request reads, or a webhook delivery's than {@see EventLimits} reads. */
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
    /** What was read at a path is not a file: a directory, a link or a submodule. */
    case NotAFile = 'not_a_file';
    /**
     * A write compared what it names with what the branch holds, and they differ: a file changed
     * since it was read, is there where it was to be made or is gone, a branch to be made is there,
     * or the branch moved on while the commit was made. Nothing was written; what is there now is
     * read again before a write is tried again.
     */
    case Conflict = 'conflict';
    /** What a write names is not there: the repository, the branch, or the commit a branch is made from. */
    case Missing = 'missing';
    /**
     * A webhook delivery's headers name no forge's event: none of `X-GitHub-Event`, `X-Gitlab-Event`,
     * `X-Forgejo-Event` and `X-Gitea-Event`, or not the one of the forge it was read as.
     */
    case NotAnEvent = 'not_an_event';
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
            self::BadName => 'the tag, branch, commit, marker or number names nothing a forge is asked for',
            self::BadPath => "the file's path is not names joined by `/`, none of them empty",
            self::Empty => 'the title, the comment, the message, the branch or the change is empty',
            self::TooMany => 'the change names more files than one commit takes, or one twice',
            self::Unsupported => "the forge's API cannot do what was asked",
            self::Malformed => "the forge's answer is not the JSON it should be",
            self::TooLong => "the forge's answer is longer than is read",
            self::BadLink => "the listing's links are not written as RFC 8288 says",
            self::Elsewhere => "the listing's next page is outside the API it was asked of",
            self::Unauthorized => 'the forge asks for a token that was not given or was refused',
            self::Forbidden => 'the token may not do what was asked',
            self::RateLimited => "the forge's rate limit was reached",
            self::NotAFile => 'what is at the path is not a file',
            self::Conflict => 'the branch holds other than the write expected',
            self::Missing => 'the repository, the branch or the commit the write names is not there',
            self::NotAnEvent => "the delivery's headers name no forge's event",
            self::Answered => 'the forge answered with a status that is no answer to what was asked',
            self::Unanswered => 'nothing answered',
        };
    }
}
