<?php

declare(strict_types=1);

namespace Lunarlight\Csv;

use SensitiveParameter;

/**
 * The guard on a cell a spreadsheet would run as a formula, and the way to take it off again.
 *
 * A spreadsheet runs a cell that starts with `=`, `+`, `-` or `@`, or with their full-width forms,
 * which a spreadsheet in an East Asian locale reads as the same, after any spaces, tabs and line
 * ends; and OWASP counts a cell that starts with a tab or a carriage return among the dangerous
 * starts. Such a cell is written with a `'` before it, as OWASP advises. A plain decimal number,
 * an optional sign, digits, and optionally a `.` and digits, is a number to a spreadsheet and runs
 * nothing, so `-5` and `+5.5` are written as they are; `-5e3`, `- 5` and `-5+1` are guarded. A
 * cell of `'`s before such a cell is guarded too, so that {@see Guard::unguarded()} takes one `'` off exactly the
 * cells {@see Guard::guarded()} put one on, and every cell reads back as it was written.
 */
final class Guard
{
    /** The signs a spreadsheet starts a formula with. */
    public const array SIGNS = ['=', '+', '-', '@', "\u{FF1D}", "\u{FF0B}", "\u{FF0D}", "\u{FF20}"];

    /** What a spreadsheet passes over before it looks for a sign. */
    private const string SKIPPED = " \t\r\n";

    /** What a cell is guarded with. */
    private const string GUARD = "'";

    /** `cell` as it is written so that no spreadsheet runs it. */
    public static function guarded(#[SensitiveParameter] string $cell): string
    {
        return self::guards($cell) ? self::GUARD . $cell : $cell;
    }

    /** `cell` as it was before {@see Guard::guarded()} guarded it. */
    public static function unguarded(#[SensitiveParameter] string $cell): string
    {
        $rest = substr($cell, 1);

        return str_starts_with($cell, self::GUARD) && self::guards($rest) ? $rest : $cell;
    }

    /** A plain decimal number and nothing else, which a spreadsheet reads as a number. */
    private const string NUMBER = '/^[+-]?[0-9]+(?:\.[0-9]+)?$/D';

    /** Whether `cell` is guarded when written: a formula, or a formula with `'`s before it. */
    private static function guards(#[SensitiveParameter] string $cell): bool
    {
        $formula = ltrim($cell, self::GUARD);
        if (preg_match(self::NUMBER, $formula) === 1) {
            return false;
        }
        if (str_starts_with($formula, "\t") || str_starts_with($formula, "\r")) {
            return true;
        }
        $after = ltrim($formula, self::SKIPPED);
        foreach (self::SIGNS as $sign) {
            if (str_starts_with($after, $sign)) {
                return true;
            }
        }

        return false;
    }
}
