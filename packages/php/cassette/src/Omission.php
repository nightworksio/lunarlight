<?php

declare(strict_types=1);

namespace Lunarlight\Cassette;

/** Why a body is not in the cassette, as the format spells it. */
enum Omission: string
{
    /** It is longer than the client or the recorder keeps. */
    case TooLong = 'too_long';

    /** It holds, or may hold, a secret that cannot be taken out of it. */
    case Secret = 'secret';
}
