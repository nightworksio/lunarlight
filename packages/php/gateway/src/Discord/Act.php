<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Discord;

/** What an {@see Effect} asks the caller to do. */
enum Act: string
{
    /** Open a WebSocket at {@see Effect::$url}. What it receives goes to `received`, and its end to `closed`. */
    case Connect = 'connect';
    /**
     * Send the text frame {@see Effect::$frame}. An identification and a resumption carry the
     * token, which it redacts.
     */
    case Send = 'send';
    /** Close the WebSocket with {@see Effect::$code}. The session does not wait to be told it closed. */
    case Close = 'close';
    /** Discord dispatched {@see Effect::$dispatch}. `READY` and `RESUMED` say the session was taken up. */
    case Dispatch = 'dispatch';
    /** The session stopped for {@see Effect::$error}, and reconnecting cannot help. */
    case Stop = 'stop';
}
