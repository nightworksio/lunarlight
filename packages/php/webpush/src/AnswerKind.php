<?php

declare(strict_types=1);

namespace Lunarlight\WebPush;

/** What a push service's answer says of a push, by its name in every language. */
enum AnswerKind: string
{
    /** The push service took the message: any `2xx`, `201 Created` as RFC 8030 has it. */
    case Created = 'created';

    /** The subscription is no more, `404` or `410`: it is to be dropped, and never pushed to again. */
    case Gone = 'gone';

    /** The message is longer than the push service takes, `413`. */
    case TooLarge = 'too_large';

    /** Too many pushes, `429`: wait, as long as it says where it says. */
    case RateLimited = 'rate_limited';

    /**
     * The VAPID authorization was refused, `401` or `403`: the key is not the one the browser
     * subscribed with, or the token is wrong.
     */
    case Unauthorized = 'unauthorized';

    /**
     * Another status, which a push service answers for a request it cannot take or a failure of
     * its own.
     */
    case Other = 'other';
}
