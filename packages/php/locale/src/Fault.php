<?php

declare(strict_types=1);

namespace Lunarlight\Locale;

/** The kind of a {@see TagError}, by the name it has in every language. */
enum Fault: string
{
    /** The text is longer than {@see Tag::MOST_BYTES}. */
    case TooLong = 'too_long';

    /** The subtag cannot be where it is. */
    case Malformed = 'malformed';

    /** The variant or the extension is there twice. */
    case Repeated = 'repeated';

    /** The subtag is not in the registry, or not as what it is used for. */
    case Unregistered = 'unregistered';

    /**
     * The part cannot be said both in a language tag and in the other system's spelling: a part
     * of a tag that system has no place for, or a part of its spelling, such as the currency of
     * gettext's `@euro`, that no tag holds. Only a {@see Spelling} refuses for this.
     */
    case Unspellable = 'unspellable';

    /**
     * CLDR knows no likely script or region for the language. Only {@see Tag::maximize()} and
     * {@see Tag::minimize()} refuse a tag for this.
     */
    case NoLikelySubtags = 'no_likely_subtags';

    /**
     * The text is not UTF-8, which every tag is. Only for a text of no more than
     * {@see Tag::MOST_BYTES} bytes: a longer one is {@see Fault::TooLong} whatever it holds.
     */
    case NotUtf8 = 'not_utf8';
}
