<?php

declare(strict_types=1);

namespace Lunarlight\Cbor;

/** Why bytes are not one CBOR item in CTAP2's canonical form, by the name it has in every language. */
enum Reason: string
{
    /** The bytes are more than the limits let be read, and none of them was. */
    case TooLong = 'too_long';
    /** The bytes end inside an item: its head, its string, or the items a map or an array says it holds. */
    case Truncated = 'truncated';
    /** A head's additional information is 28, 29 or 30, which RFC 8949 reserves. */
    case Reserved = 'reserved';
    /** A head gives no length, and the item is ended by a break. */
    case Indefinite = 'indefinite';
    /** A head's number is written in more bytes than it needs, a second spelling of the same item. */
    case NotMinimal = 'not_minimal';
    /** The item is tagged. */
    case Tag = 'tag';
    /** The item is a floating-point number. */
    case Float = 'float';
    /** The item is a simple value other than `false`, `true` and `null`. */
    case Simple = 'simple';
    /** The item is text that is not UTF-8. */
    case Utf8 = 'utf8';
    /** A map or an array is nested deeper than is read. */
    case Depth = 'depth';
    /** The bytes hold more items than are read. */
    case Items = 'items';
    /** A map's key is written before the key it follows, as bytes compare. */
    case Unsorted = 'unsorted';
    /** A map's key is the key before it again. */
    case DuplicateKey = 'duplicate_key';
    /** Something follows the one item. */
    case Trailing = 'trailing';

    /** What the reason says, as the Rust crate says it. */
    public function says(): string
    {
        return match ($this) {
            self::TooLong => 'the CBOR is longer than is read',
            self::Truncated => 'the CBOR ends inside an item',
            self::Reserved => "a head's additional information is one RFC 8949 reserves",
            self::Indefinite => "an item's length is not given before it",
            self::NotMinimal => "a head's number is not written in its fewest bytes",
            self::Tag => 'an item is tagged',
            self::Float => 'an item is a floating-point number',
            self::Simple => 'an item is a simple value other than false, true and null',
            self::Utf8 => 'a text is not UTF-8',
            self::Depth => 'a map or an array is nested deeper than is read',
            self::Items => 'the CBOR holds more items than are read',
            self::Unsorted => "a map's key is written before the key it follows",
            self::DuplicateKey => "a map's key is written twice",
            self::Trailing => 'something follows the item',
        };
    }
}
