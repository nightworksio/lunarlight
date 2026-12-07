<?php

declare(strict_types=1);

namespace Lunarlight\Mail;

/** One of a message's lists of recipients, by the name a vector writes it with. */
enum Listed: string
{
    /** `To`. */
    case To = 'to';

    /** `Cc`. */
    case Cc = 'cc';

    /** `Bcc`, written in the envelope alone unless the message says so. */
    case Bcc = 'bcc';
}
