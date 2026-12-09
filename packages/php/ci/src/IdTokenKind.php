<?php

declare(strict_types=1);

namespace Lunarlight\Ci;

/** Why the run's ID token was not had, by its name in every language. */
enum IdTokenKind: string
{
    /** No CI here runs the job, as its variables say. */
    case NoCi = 'no_ci';
    /** The job's CI hands it no token in a way read here, unless the caller names the variable that holds one. */
    case Unsupported = 'unsupported';
    /** The CI leaves the choice to the job: the variable GitLab's `id_tokens` names, Azure's service connection. */
    case Unnamed = 'unnamed';
    /** The variable that holds the token is not set. */
    case NotSet = 'not_set';
    /** The variables a request for the token is made of are not set: the job is not granted it. */
    case NotGranted = 'not_granted';
    /** The URL to ask is not `https`, or plain `http` to this machine. */
    case Address = 'address';
    /** The CI answered with a status that is no success. */
    case Refused = 'refused';
    /** The CI's answer is longer than is read. */
    case TooLong = 'too_long';
    /** The CI's answer is not JSON with the token where it writes it. */
    case Unanswered = 'unanswered';
    /** The token is no JWT of at most {@see IdToken::MOST_BYTES} whose claims are a JSON object. */
    case Unreadable = 'unreadable';
    /** The token is not meant for the audience asked. */
    case Audience = 'audience';
    /** Nothing answered the request. */
    case Unreachable = 'unreachable';
}
