<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use SensitiveParameter;

/**
 * Reading a field 86 that is structured with code words between slashes, in the two layouts the
 * banks that write them describe.
 *
 * Code words closed by a slash, as ING writes them: `/EREF/E2E-1//CNTP/<account>/<BIC>/<name>/
 * <city>//REMI/USTD//Invoice 12/`. The code words come in one order, a subfield may hold slashes
 * of its own except in `CNTP`, so a code word ends where the closing slash is followed by a code
 * word that comes later in the order. `CNTP` is the counterparty, and `REMI` a code, an issuer and
 * the remittance information. A line is cut at its width wherever that falls, so the lines are
 * joined with nothing between them.
 *
 * Code words in running text, as RegioBank writes them: the first line is the counterparty's
 * account, a space and their name, the second may be their address, and the code words start on a
 * line of their own with `/trtp/` or `/rtyp/`, in small letters. A value runs to the next code
 * word, and may hold slashes of its own.
 *
 * Beside such a field the customer's reference of field 61 is no end-to-end reference, so an
 * entry with code words has one only from `EREF`.
 *
 * @internal
 */
final class Coded
{
    /** The code words closed by a slash, in the one order they come in. */
    private const array ORDERED = [
        'RTRN', 'CREF', 'EREF', 'PREF', 'IREF', 'MARF', 'CSID', 'CNTP', 'REMI', 'PURP', 'ULTC', 'ULTD', 'EXCH', 'CHGS',
    ];

    /** The code words in running text, as they are written there, and the name each is kept under. */
    private const array RUNNING = [
        [
            '/ultd//name/',
            'ULTD',
        ], ['/ordp//id/', 'ORDP'], ['/benm//id/', 'BENM'], ['/trtp/', 'TRTP'], ['/rtyp/', 'RTYP'],
        [
            '/csid/',
            'CSID',
        ], ['/name/', 'NAME'], ['/marf/', 'MARF'], ['/remi/', 'REMI'], ['/iban/', 'IBAN'], ['/bic/', 'BIC'],
        [
            '/eref/',
            'EREF',
        ], ['/rtrn/', 'RTRN'], ['/pref/', 'PREF'], ['/nrtx/', 'NRTX'], ['/pind/', 'PIND'], ['/addr/', 'ADDR'],
        [
            '/bban/',
            'BBAN',
        ], ['/iref/', 'IREF'], ['/isdt/', 'ISDT'], ['/svcl/', 'SVCL'], ['/swoc/', 'SWOC'], ['/swod/', 'SWOD'],
        ['/sha1/', 'SHA1'],
    ];

    /** What opens the code words in running text. */
    private const array OPENING = ['/trtp/', '/rtyp/'];

    /** What field 86 `content` says, where it is written with code words between slashes. */
    public static function parse(#[SensitiveParameter] string $content): ?Narrative
    {
        $read = self::closed(Text::trim(implode('', Text::lines($content))));

        return $read === null ? self::ofRunning($content) : self::ofClosed($read);
    }

    /**
     * @param list<array{string, string}> $words
     */
    private static function word(#[SensitiveParameter] array $words, string $name): ?string
    {
        foreach ($words as [$known, $value]) {
            if ($known === $name) {
                return $value;
            }
        }

        return null;
    }

    /**
     * The code word `text` opens with, at `from` in the order or later, and what follows it.
     *
     * @return ?array{int, string}
     */
    private static function opening(#[SensitiveParameter] string $text, int $from): ?array
    {
        for ($index = $from; $index < \count(self::ORDERED); ++$index) {
            $marker = '/' . self::ORDERED[$index] . '/';
            if (str_starts_with($text, $marker)) {
                return [$index, substr($text, \strlen($marker))];
            }
        }

        return null;
    }

    /**
     * The code words of `text`, where it is written with code words closed by a slash.
     *
     * @return ?list<array{string, string}>
     */
    private static function closed(#[SensitiveParameter] string $text): ?array
    {
        $found = [];
        for ($next = self::opening($text, 0); $next !== null;) {
            [$index, $body] = $next;
            $cut = null;
            foreach (\array_slice(self::ORDERED, $index + 1) as $later) {
                $at = strpos($body, "//{$later}/");
                if ($at !== false && ($cut === null || $at < $cut)) {
                    $cut = $at;
                }
            }
            // The first of the two slashes closes this code word.
            [$value, $rest] = $cut === null
                ? [str_ends_with($body, '/') ? substr($body, 0, -1) : $body, '']
                : [substr($body, 0, $cut), substr($body, $cut + 1)];
            $found[] = [self::ORDERED[$index], $value];
            $next = self::opening($rest, $index + 1);
        }

        return $found === [] ? null : $found;
    }

    /** @param list<array{string, string}> $words */
    private static function ofClosed(#[SensitiveParameter] array $words): Narrative
    {
        $party = explode('/', self::word($words, 'CNTP') ?? '');
        $subfield = static fn(int $at): ?string => isset($party[$at]) ? Text::stated($party[$at]) : null;
        [$account, $bic, $name] = [$subfield(0), $subfield(1), $subfield(2)];
        $remittance = explode('/', self::word($words, 'REMI') ?? '');
        $description = \count($remittance) < 3 ? null : Text::stated(implode('/', \array_slice($remittance, 2)));

        return new Narrative(
            name: $name,
            account: $account,
            description: $description,
            keywords: $bic === null ? $words : [...$words, ['BIC', $bic]],
            coded: true,
        );
    }

    /**
     * The code words of `text`, written in running text, the first of a name kept.
     *
     * @return list<array{string, string}>
     */
    private static function running(#[SensitiveParameter] string $text): array
    {
        // The code words are in ASCII, so the text in small letters has every one of them at the
        // place it has in the text itself.
        $lower = strtolower($text);
        $marks = [];
        for ($at = strpos($lower, '/'); $at !== false; $at = strpos($lower, '/', $at + 1)) {
            $last = $marks === [] ? null : $marks[\count($marks) - 1];
            $free = $last === null || $at >= $last[1];
            foreach (self::RUNNING as [$written, $name]) {
                if ($free && substr($lower, $at, \strlen($written)) === $written) {
                    $marks[] = [$at, $at + \strlen($written), $name];
                    break;
                }
            }
        }
        $found = [];
        foreach ($marks as $index => [, $from, $name]) {
            $end = isset($marks[$index + 1]) ? $marks[$index + 1][0] : \strlen($text);
            if (self::word($found, $name) === null) {
                $found[] = [$name, Text::trim(substr($text, $from, $end - $from))];
            }
        }

        return $found;
    }

    private static function ofRunning(#[SensitiveParameter] string $content): ?Narrative
    {
        $written = Text::lines($content);
        $at = null;
        foreach ($written as $index => $line) {
            $lower = strtolower(Text::trimStart($line));
            if (str_starts_with($lower, self::OPENING[0]) || str_starts_with($lower, self::OPENING[1])) {
                $at = $index;
                break;
            }
        }
        if ($at === null) {
            return null;
        }
        $keywords = self::running(Text::trim(implode('', \array_slice($written, $at))));
        // The line above the code words names the counterparty, and the code words say it again
        // where the bank knows more.
        $first = $at === 0 ? '' : Text::trim($written[0]);
        $space = strpos($first, ' ');
        [$number, $holder] = $space === false ? ['', ''] : [substr($first, 0, $space), substr($first, $space + 1)];
        $told = static function (string $name) use ($keywords): ?string {
            $value = self::word($keywords, $name);

            return $value === null ? null : Text::stated($value);
        };

        return new Narrative(
            name: $told('NAME') ?? Text::stated($holder),
            account: $told('IBAN') ?? $told('BBAN') ?? Text::stated($number),
            description: $told('REMI'),
            keywords: $keywords,
            coded: true,
        );
    }
}
