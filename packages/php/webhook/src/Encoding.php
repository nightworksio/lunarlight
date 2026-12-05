<?php

declare(strict_types=1);

namespace Lunarlight\Webhook;

/** How a signature or a token is written. */
enum Encoding: string
{
    /** As it is. */
    case Text = 'text';

    /** In hex, in either case. */
    case Hex = 'hex';

    /** In padded, standard base64. */
    case Base64 = 'base64';
}
