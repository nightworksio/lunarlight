<?php

declare(strict_types=1);

namespace Lunarlight\Backoff;

/** Which way an {@see Admission} went, by the name it has in every language. */
enum AdmissionKind: string
{
    /** Let through: the breaker is closed. */
    case Closed = 'closed';

    /** Let through as the one trial of a half-open breaker. */
    case Trial = 'trial';

    /** Refused: the breaker is open, and its pause not over. */
    case Open = 'open';

    /** Refused: the breaker is half-open, and another request is its trial. */
    case Trying = 'trying';
}
