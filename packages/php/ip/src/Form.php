<?php

declare(strict_types=1);

namespace Lunarlight\Ip;

/** The form an IPv6 address carries an IPv4 one in, by the name it has in every language. */
enum Form: string
{
    /** `::ffff:0:0/96`, IPv4-mapped (RFC 4291, section 2.5.5.2): how a socket of both families shows an IPv4 peer. */
    case Mapped = 'mapped';
    /** `::/96` but `::` and `::1`, IPv4-compatible (RFC 4291, section 2.5.5.1), deprecated. */
    case Compatible = 'compatible';
    /** `::ffff:0:0:0/96`, IPv4-translated (RFC 2765, section 2.1). */
    case Translated = 'translated';
    /** `64:ff9b::/96`, NAT64's well-known prefix (RFC 6052, section 2.1). */
    case Nat64 = 'nat64';
    /** `2002::/16`, 6to4 (RFC 3056, section 2), the relay's IPv4 address next. */
    case SixToFour = '6to4';
    /** `2001::/32`, Teredo (RFC 4380, section 4): the server's address, and the client's inverted. */
    case Teredo = 'teredo';
    /** An ISATAP interface identifier, `0:5efe` or `200:5efe` and an IPv4 address, under any prefix (RFC 5214). */
    case Isatap = 'isatap';
}
