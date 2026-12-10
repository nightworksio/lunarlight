<?php

declare(strict_types=1);

namespace Lunarlight\Ical;

/** Whether an event is sure to happen, as `STATUS` says, by the word RFC 5545 writes it as. */
enum Status: string
{
    /** It may happen. */
    case Tentative = 'TENTATIVE';
    /** It happens. */
    case Confirmed = 'CONFIRMED';
    /** It does not happen, and takes no time. */
    case Cancelled = 'CANCELLED';
}
