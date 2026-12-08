<?php

declare(strict_types=1);

namespace Lunarlight\Http;

/** Why the links a response points onward with could not be read, by its name in every language. */
enum LinkFault: string
{
    /** The field is longer than {@see Link::MOST_BYTES}. */
    case TooLong = 'too_long';
    /**
     * It holds more than {@see Link::MOST_LINKS} links, or a link more than
     * {@see Link::MOST_PARAMETERS} parameters.
     */
    case TooMany = 'too_many';
    /** It is not written as RFC 8288 says. */
    case Malformed = 'malformed';

    /** What is wrong, as a sentence without its full stop. */
    public function says(): string
    {
        return match ($this) {
            self::TooLong => 'its links are longer than are read',
            self::TooMany => 'it has more links, or parameters on a link, than are read',
            self::Malformed => 'its links are not written as RFC 8288 says',
        };
    }
}
