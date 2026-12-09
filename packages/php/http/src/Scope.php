<?php

declare(strict_types=1);

namespace Lunarlight\Http;

/** Which requests a jar sends a cookie with, by its name in every language. */
enum Scope: string
{
    /** Those to the scheme, host and port that set it, and no other: a `Domain` widens nothing. */
    case Origin = 'origin';
    /**
     * Those RFC 6265 sends it with: to the host that set it on any port and over either scheme, or,
     * where its `Domain` names one, to that domain and every host under it.
     */
    case Host = 'host';
}
