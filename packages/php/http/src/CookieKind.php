<?php

declare(strict_types=1);

namespace Lunarlight\Http;

/** What a cookie or a `Cookie` header could not be written with, by its name in every language. */
enum CookieKind: string
{
    /** A name that is no token. */
    case Name = 'name';
    /** A value that holds a byte a cookie does not. */
    case Value = 'value';
    /** A domain or a path that would not read back as written. */
    case Attribute = 'attribute';

    /** What is wrong, as a sentence without its full stop. */
    public function says(): string
    {
        return match ($this) {
            self::Name => "a cookie's name is a token",
            self::Value => "a cookie's value is printable ASCII without a space, `\"`, `,`, `;` or `\\`",
            self::Attribute => "a cookie's domain is letters, digits, `-` and `.`, and its path starts with `/` "
                . 'and holds no `;` or control',
        };
    }
}
