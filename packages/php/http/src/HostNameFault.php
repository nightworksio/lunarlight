<?php

declare(strict_types=1);

namespace Lunarlight\Http;

/** What is wrong with a text that is no host name, by its name in every language. */
enum HostNameFault: string
{
    /** It is empty. */
    case Empty = 'empty';
    /** It is longer than a name is, its root's dot left out. */
    case TooLong = 'too_long';
    /** A label is empty: two dots together, or a dot first. */
    case EmptyLabel = 'empty_label';
    /** A label is longer than a label is. */
    case LabelTooLong = 'label_too_long';
    /** It holds a character other than a letter, digit, hyphen or dot. */
    case Character = 'character';
    /** A label begins or ends with a hyphen. */
    case Hyphen = 'hyphen';
    /** Its last label is a number, which a URL parser reads as an address. */
    case Numeric = 'numeric';

    /** What is wrong, as a sentence without its full stop. */
    public function says(): string
    {
        return 'the host name ' . match ($this) {
            self::Empty => 'is empty',
            self::TooLong => 'is longer than a name is',
            self::EmptyLabel => 'has an empty label',
            self::LabelTooLong => 'has a label longer than a label is',
            self::Character => 'holds a character other than a letter, digit, hyphen or dot',
            self::Hyphen => 'has a label that begins or ends with a hyphen',
            self::Numeric => 'ends in a number, which is read as an address',
        };
    }
}
