<?php

declare(strict_types=1);

namespace Lunarlight\Backoff;

/** What a request a breaker let through came to, by the name it has in every language. */
enum OutcomeKind: string
{
    /** The service answered, whatever it answered, short of a failure or a rate limit. */
    case Answered = 'answered';

    /** The service failed. */
    case Failed = 'failed';

    /** The service refused it for its rate limit. */
    case Throttled = 'throttled';

    /** The request was never sent, or was given up before it was answered. */
    case Untold = 'untold';
}
