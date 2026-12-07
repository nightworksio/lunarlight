<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use Lunarlight\Statement\Unreadable;
use SensitiveParameter;

/**
 * What is wrong with one value, before the reader that holds the line number turns it into a
 * refusal: the parsers of amounts and dates are handed a cell and know nothing of where it stood.
 *
 * @internal
 */
enum Flaw
{
    case Amount;
    case OutOfRange;
    case Date;

    /**
     * `read`, or the refusal of its flaw on `line`.
     *
     * @template T
     *
     * @param T|self $read
     *
     * @return T
     */
    public static function sure(#[SensitiveParameter] mixed $read, int $line): mixed
    {
        return $read instanceof self ? throw $read->at($line) : $read;
    }

    /**
     * `read`, or nothing where it has a flaw.
     *
     * @template T
     *
     * @param T|self $read
     *
     * @return ?T
     */
    public static function ok(#[SensitiveParameter] mixed $read): mixed
    {
        return $read instanceof self ? null : $read;
    }

    /** The refusal of this flaw on `line`. */
    public function at(int $line): Unreadable
    {
        return match ($this) {
            self::Amount => Refused::badAmount($line),
            self::OutOfRange => Refused::amountOutOfRange($line),
            self::Date => Refused::badDate($line),
        };
    }
}
