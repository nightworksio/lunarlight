<?php

declare(strict_types=1);

namespace Lunarlight\Gateway;

/**
 * Why nothing answered the request for a connection, by the name it has in every language.
 */
enum Unanswered: string
{
    /** The request may not reach its host, as where a policy keeps it from an address. */
    case Refused = 'refused';
    /** No connection was made. */
    case Unconnected = 'unconnected';
    /** The connection broke off. */
    case Broken = 'broken';
    /** The host did not answer in time. */
    case TimedOut = 'timed_out';
}
