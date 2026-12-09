<?php

declare(strict_types=1);

namespace Lunarlight\Http;

/** Why the answer to a JSON call is not the JSON it should be, by its name in every language. */
enum CallKind: string
{
    /** The status is no success. */
    case Status = 'status';
    /** The body was longer than the request reads. */
    case TooLong = 'too_long';
    /** The answer names a media type that is not JSON. */
    case NotJson = 'not_json';
}
