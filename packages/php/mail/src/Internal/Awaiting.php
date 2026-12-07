<?php

declare(strict_types=1);

namespace Lunarlight\Mail\Internal;

/**
 * What a session waits for a reply to.
 *
 * @internal
 */
enum Awaiting
{
    case Greeting;
    case Hello;
    case StartingTls;
    case Authenticating;
    case LoggingIn;
    case Proving;
    case Mail;
    case Recipient;
    case Data;
    case Sent;
}
