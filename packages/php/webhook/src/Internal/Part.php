<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Internal;

/**
 * One piece of what was signed. A string beside these is signed as it is.
 *
 * @internal
 */
enum Part
{
    /** The body, byte for byte as it was received. */
    case Body;

    /** The time, as it was written. */
    case Time;

    case Id;

    case KeyId;

    case Method;

    case Url;

    /** The URL with the characters HubSpot lists decoded in its query. */
    case DecodedUrl;

    /**
     * The fields of a form, sorted; nothing where the URL holds the hash of the body, which is then
     * checked instead.
     */
    case Fields;
}
