<?php

declare(strict_types=1);

namespace Lunarlight\Units;

use InvalidArgumentException;
use Lunarlight\Named\Nearest;
use Lunarlight\Units\Internal\Exact;
use SensitiveParameter;

/**
 * Sizes in bytes, read and written in decimal and binary units, each by its own symbol, as the Rust
 * crate `lunarlight-units` reads and writes them.
 */
final class Size
{
    /**
     * The most bytes of a size's text: a size is a number and a unit, and a text longer than this is
     * no size anybody wrote, so it is refused before it is read.
     */
    public const int MOST_TEXT_BYTES = 64;

    /**
     * The most digits after the point that are read, once the zeros at their end are left off. The
     * largest unit is 2⁶⁰ bytes, less than 10¹⁹, so a nineteenth digit of any unit is worth less than a
     * byte.
     */
    public const int MOST_FRACTION_DIGITS = 18;

    /**
     * The most bytes a size is: the most a signed count of 64 bits holds, 8 EiB less a byte, which is
     * PHP's own largest integer and what a file's size is on every system.
     */
    public const int MOST_BYTES = PHP_INT_MAX;

    /** ASCII's white space, as Rust's `trim_ascii` takes it: no vertical tab and no NUL. */
    private const string SPACE = " \t\n\x0C\r";

    /** The letters a unit's prefix starts with, smallest first: kilo or kibi, mega or mebi, and so on. */
    private const string PREFIXES = 'kmgtpe';

    /**
     * `bytes` written in the largest unit of `system` it fills, to `places` places, as
     * {@see Written::of()} rounds it: `1.5 GB`, `1.4 GiB`, `512 B`.
     *
     * @throws InvalidArgumentException where `bytes` is negative
     */
    public static function write(int $bytes, System $system, ?Places $places = null): string
    {
        return (string) Written::of($bytes, $system, $places);
    }

    /**
     * The count of bytes `text` writes, a number and a unit.
     *
     * The number is digits, with at most one point between two of them; the unit is one of
     * {@see Unit}'s symbols as it is written, case included, or nothing, which is bytes. ASCII white
     * space may stand around both and between them. A fraction is read to the nearest byte, a half up.
     * A spelling that names a unit only by a convention some programs keep and others do not is
     * refused: `KB`, `kb`, `Mb`, `kib`; a bare letter is read as `bare` says, and refused where it
     * says nothing.
     *
     * @throws UnitsError where the text is no size, saying why
     */
    public static function read(#[SensitiveParameter] string $text, Bare $bare = Bare::Refused): int
    {
        if (\strlen($text) > self::MOST_TEXT_BYTES) {
            throw new UnitsError(Reason::TooLong);
        }
        $text = trim($text, self::SPACE);
        if ($text === '') {
            throw new UnitsError(Reason::Empty);
        }
        // The number runs to the first letter or white space, so that a sign, a comma or a digit of
        // another script is the number's fault, and not taken for a unit.
        $end = strcspn($text, self::SPACE . 'abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ');
        [$whole, $fraction] = self::digits(substr($text, 0, $end));
        $unit = self::unit(ltrim(substr($text, $end), self::SPACE), $bare);
        // Zeros at the end of a fraction say nothing of its size.
        $fraction = rtrim($fraction, '0');
        if (\strlen($fraction) > self::MOST_FRACTION_DIGITS) {
            throw new UnitsError(Reason::Places);
        }
        if ($unit === Unit::Byte && $fraction !== '') {
            throw new UnitsError(Reason::PartialByte);
        }

        return self::bytes($whole, $fraction, $unit->bytes()) ?? throw new UnitsError(Reason::TooLarge);
    }

    /**
     * The digits before and after the point of `number`, where it is digits with at most one point
     * between two of them.
     *
     * @return array{string, string}
     */
    private static function digits(#[SensitiveParameter] string $number): array
    {
        $parts = explode('.', $number, 2);
        $whole = $parts[0];
        $fraction = $parts[1] ?? '';
        $decimal = static fn(
            #[SensitiveParameter]
            string $part,
        ): bool => strspn($part, '0123456789') === \strlen($part);
        if ($whole === '' || (\count($parts) === 2 && $fraction === '') || !$decimal($whole) || !$decimal($fraction)) {
            throw new UnitsError(Reason::Number);
        }

        return [$whole, $fraction];
    }

    /** The unit `written` names, a bare letter read as `bare` says. */
    private static function unit(#[SensitiveParameter] string $written, Bare $bare): Unit
    {
        if ($written === '') {
            return Unit::Byte;
        }
        // A symbol is read as it is written, case included.
        $named = Unit::tryFrom($written);
        if ($named !== null) {
            return $named;
        }
        $folded = strtolower($written);
        $prefix = \strlen($folded) === 1 ? strpos(self::PREFIXES, $folded) : false;
        $system = $bare->system();
        if ($prefix !== false && $system !== null) {
            return $system->units()[$prefix + 1];
        }
        $spelt = $prefix !== false || array_any(
            Unit::cases(),
            static fn(Unit $unit): bool => strtolower($unit->value) === $folded,
        );

        // A spelling that could mean several sizes is told apart from a slip of one: `KB` names no
        // one symbol to suggest, and `MBB` names `MB`.
        $symbols = array_map(static fn(Unit $unit): string => $unit->value, Unit::cases());

        throw $spelt
            ? new UnitsError(Reason::Ambiguous)
            : new UnitsError(Reason::Unit, Nearest::to($written, $symbols));
    }

    /**
     * `whole.fraction` units of `unit` bytes each, to the nearest byte, a half up, where that is at
     * most {@see Size::MOST_BYTES}; null otherwise.
     *
     * @param positive-int $unit
     */
    private static function bytes(
        #[SensitiveParameter]
        string $whole,
        #[SensitiveParameter]
        string $fraction,
        int $unit,
    ): ?int {
        $whole = ltrim($whole, '0');
        $most = (string) self::MOST_BYTES;
        // A number of more digits than the most, or of as many that sorts after it, is past it.
        if (\strlen($whole) > \strlen($most) || (\strlen($whole) === \strlen($most) && strcmp($whole, $most) > 0)) {
            return null;
        }
        $count = (int) $whole;
        if ($count > intdiv(self::MOST_BYTES, $unit)) {
            return null;
        }
        $part = $fraction === '' ? 0 : Exact::rounded((int) $fraction, $unit, 10 ** \strlen($fraction));
        $bytes = $count * $unit;

        return $part > self::MOST_BYTES - $bytes ? null : $bytes + $part;
    }
}
