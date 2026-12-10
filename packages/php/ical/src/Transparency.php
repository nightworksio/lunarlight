<?php

declare(strict_types=1);

namespace Lunarlight\Ical;

/** Whether an event takes the time it is at, as `TRANSP` says, by the word RFC 5545 writes it as. */
enum Transparency: string
{
    /** The time is taken, and shows as busy. */
    case Opaque = 'OPAQUE';
    /** A note at a time, which leaves it free. */
    case Transparent = 'TRANSPARENT';
}
