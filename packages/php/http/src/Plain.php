<?php

declare(strict_types=1);

namespace Lunarlight\Http;

/** Where a {@see Base} may be plain `http`, which whoever is on the way reads. */
enum Plain
{
    /** Nowhere: only `https`. */
    case Refused;
    /** To this machine's own loopback address alone: `localhost`, `127.0.0.1` or `[::1]`. */
    case Loopback;
    /** To any host, as the caller allowed. */
    case Allowed;
}
