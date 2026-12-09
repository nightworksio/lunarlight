<?php

declare(strict_types=1);

namespace Lunarlight\Http;

/** Which rule of the normal form a target breaks, in the order they are asked, by its name in every language. */
enum TargetKind: string
{
    /** It is longer than is read. */
    case TooLong = 'too_long';
    /** It is not a path from the root, or carries a fragment. */
    case NotOrigin = 'not_origin';
    /**
     * A dot segment, an empty segment but the last, a `;`, or an encoded backslash in the path; or a
     * segment that an encoded slash or backslash parts into a `.`, a `..` or an empty piece.
     */
    case Segment = 'segment';
    /** A byte a URL's path or query is not made of. */
    case Character = 'character';
    /** A `%` not followed by two hexadecimal digits. */
    case Escape = 'escape';
    /** A percent-encoding in the path of a control character, `%00` to `%1F` or `%7F`. */
    case Control = 'control';
    /** A percent-encoding in the path of an unreserved character or of `%` itself. */
    case NeedlessEscape = 'needless_escape';
    /** A segment's escapes decode to no UTF-8. */
    case Text = 'text';
    /** A segment whose decoding ends in a dot or a space, at its end or before an encoded slash or backslash. */
    case Trimmed = 'trimmed';
    /** A query parameter whose name holds a percent-encoding. */
    case EncodedName = 'encoded_name';

    /** What is wrong, as a sentence without its full stop. */
    public function says(): string
    {
        return match ($this) {
            self::TooLong => 'the target is longer than is read',
            self::NotOrigin => 'a target is a path from the root, without a fragment',
            self::Segment => "a target's path holds no dot segment, empty segment, `;` or encoded backslash, "
                . 'encoded slashes included',
            self::Character => "a target holds only what a URL's path and query are made of",
            self::Escape => 'a `%` is not followed by two hexadecimal digits',
            self::Control => "a target's path escapes no control character",
            self::NeedlessEscape => "a target's path escapes no unreserved character and no `%`",
            self::Text => "a segment of the target's path decodes to no UTF-8",
            self::Trimmed => "a segment of the target's path ends in a dot or a space, encoded slashes included",
            self::EncodedName => "a query parameter's name holds no escape",
        };
    }
}
