<?php

declare(strict_types=1);

namespace Lunarlight\Cbor;

/** What an item is. */
enum Shape
{
    /** An integer, major type 0 or 1. */
    case Integer;
    /** A byte string. */
    case Bytes;
    /** A text string, which is UTF-8. */
    case Text;
    /** An array, its items in order. */
    case Array;
    /** A map, its keys in order, each with its value. */
    case Map;
    /** `false` or `true`. */
    case Bool;
    /** `null`. */
    case Null;
}
