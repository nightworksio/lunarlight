<?php

declare(strict_types=1);

namespace Lunarlight\Http;

/** Why a jar did not keep a cookie, by its name in every language. */
enum JarKind: string
{
    /** The URL is no `http` or `https` URL with a host. */
    case Url = 'url';
    /** A name, a value, a path or a domain holds a control character. */
    case Character = 'character';
    /** The name and the value are longer than 4096 bytes together. */
    case TooLong = 'too_long';
    /** The `Domain` is no domain the host is within. */
    case Domain = 'domain';
    /** The `Domain` is a public suffix, and not the host itself. */
    case PublicSuffix = 'public_suffix';
    /** It is `Secure`, and was set over plain `http`. */
    case Secure = 'secure';
    /** It would stand beside a `Secure` cookie of its name where that one goes, set over plain `http`. */
    case Overwrite = 'overwrite';
    /** It is `SameSite=None` and not `Secure`. */
    case SameSite = 'same_site';
    /** Its name starts with `__Secure-` or `__Host-`, and it does not hold to what the prefix says. */
    case Prefix = 'prefix';

    /** What is wrong, as a sentence without its full stop. */
    public function says(): string
    {
        return match ($this) {
            self::Url => 'a cookie is kept for an `http` or `https` URL with a host',
            self::Character => 'a cookie holds no control character',
            self::TooLong => "a cookie's name and value are 4096 bytes at most together",
            self::Domain => "a cookie's domain is one the host that set it is within",
            self::PublicSuffix => "a cookie's domain is no public suffix",
            self::Secure => 'a secure cookie is set over `https`',
            self::Overwrite => 'plain `http` sets no cookie beside a secure one of its name',
            self::SameSite => 'a cookie sent from every site is secure',
            self::Prefix => 'a `__Secure-` cookie is secure, and a `__Host-` one secure, with no domain and the '
                . 'path `/`',
        };
    }
}
