<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Slack;

/** What an {@see Effect} asks the caller to do. */
enum Act: string
{
    /** Send {@see Effect::$request}, and hand what it came to to `answered`. */
    case Open = 'open';
    /**
     * Open a WebSocket at {@see Effect::$address}, as the connection {@see Effect::$link}. Its
     * query holds a ticket, which it redacts.
     */
    case Connect = 'connect';
    /** Send the text frame {@see Effect::$frame} over the connection {@see Effect::$link}. */
    case Send = 'send';
    /**
     * Close the connection {@see Effect::$link} with {@see Effect::$code}. The session does not
     * wait to be told it closed.
     */
    case Close = 'close';
    /**
     * Slack greeted a connection, ready to deliver, saying how many the app holds
     * ({@see Effect::$connections}) where it did.
     */
    case Hello = 'hello';
    /** Slack delivered {@see Effect::$envelope}, which the caller acknowledges. */
    case Envelope = 'envelope';
    /** The session stopped for {@see Effect::$error}, and asking again cannot help. */
    case Stop = 'stop';
}
