<?php

declare(strict_types=1);

namespace Lunarlight\Http;

/** What is wrong with a text that is no {@see Base}, by its name in every language. */
enum BaseFault: string
{
    /** It holds a byte that is not printable ASCII, which a URL writes encoded. */
    case Character = 'character';
    /** It is neither `https://` nor `http://`, in lower case. */
    case Scheme = 'scheme';
    /** It is `http` to a host plain HTTP may not be sent to. */
    case Plain = 'plain';
    /** Its authority has a login: a user, and perhaps a password. */
    case Login = 'login';
    /** It has no host, a host that the readers of a URL read differently, or a port that is not digits. */
    case Host = 'host';
    /** It has a query, where it is a base. */
    case Query = 'query';
    /** It has a fragment. */
    case Fragment = 'fragment';

    /** What is wrong, as a sentence without its full stop. */
    public function says(): string
    {
        return match ($this) {
            self::Character => 'the URL holds a character a URL writes encoded',
            self::Scheme => 'the URL is neither https nor http',
            self::Plain => 'the URL is plain http to a host it may not be sent to',
            self::Login => 'the URL has a login in it',
            self::Host => 'the URL has no host that every reader finds, or a port that is not a number up to 65535',
            self::Query => 'the URL has a query',
            self::Fragment => 'the URL has a fragment',
        };
    }
}
