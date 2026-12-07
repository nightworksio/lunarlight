<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Tests;

use Lunarlight\Statement\Format;
use Lunarlight\Tools\Files;

/**
 * Files the vectors do not hold, each a file of `vectors/statement` changed in one place or
 * written whole, for what only a file of that shape reaches: the expected answer is the kind of
 * the refusal, or `read`.
 */
final class Cases
{
    /** The largest amount a statement holds, in the notation of MT940. */
    private const string MOST = '9999999999999,99';

    /**
     * Each case by its name: the format it is read as, the year, the file, the ceilings, and
     * what is answered.
     *
     * @return array<string, array{?Format, int, string, array<string, int>, string}>
     */
    public static function all(): array
    {
        return [...self::csv(), ...self::paypal(), ...self::camt(), ...self::xml(), ...self::mt940(), ...self::coda()];
    }

    /** The bytes of the vector file at `path`, below `vectors/statement/`. */
    public static function file(string $path): string
    {
        return Files::read(Files::repository("vectors/statement/{$path}"));
    }

    /**
     * The vector file at `path` with each key of `edits` replaced by its value.
     *
     * @param array<string, string> $edits
     */
    private static function edited(string $path, array $edits): string
    {
        $bytes = self::file($path);
        foreach ($edits as $from => $to) {
            \assert(str_contains($bytes, $from), "{$path} has {$from}");
            $bytes = str_replace($from, $to, $bytes);
        }

        return $bytes;
    }

    /** @return array<string, array{?Format, int, string, array<string, int>, string}> */
    private static function csv(): array
    {
        $n26 = static fn(string $from, string $to): string => self::edited('csv/n26/signed.csv', [$from => $to]);
        $revolut = static fn(string $currency): string => self::edited('csv/revolut/states-and-fees.csv', ['1200,0,JPY' => "1200,0,{$currency}"]);

        return [
            'csv: a point with nothing after it' => [Format::N26Csv, 0, $n26('-49.99', '-49.'), [], 'bad_amount'],
            'csv: a fraction that is not digits' => [Format::N26Csv, 0, $n26('-49.99', '-49.9a'), [], 'bad_amount'],
            'csv: a whole that is not digits' => [Format::N26Csv, 0, $n26('-49.99', 'x49'), [], 'bad_amount'],
            'csv: rounded past the largest amount' => [Format::N26Csv, 0, $n26('-49.99', '9999999999999.995'), [], 'amount_out_of_range'],
            'csv: past the largest amount' => [Format::N26Csv, 0, $n26('-49.99', '10000000000000000'), [], 'amount_out_of_range'],
            'csv: a day with a letter' => [Format::N26Csv, 0, $n26('2026-04-03,', '2026-0a-03,'), [], 'bad_date'],
            'csv: a day in another pattern' => [Format::N26Csv, 0, $n26('2026-04-03,', '2026/04/03,'), [], 'bad_date'],
            'csv: a currency of three decimals' => [Format::RevolutCsv, 0, $revolut('BHD'), [], 'read'],
            'csv: a currency of four decimals' => [Format::RevolutCsv, 0, $revolut('CLF'), [], 'read'],
            'csv: more lines than the ceiling' => [Format::N26Csv, 0, self::file('csv/n26/signed.csv'), ['lines' => 2], 'too_many_lines'],
            'csv: lines past the ceiling, the last unended' => [Format::N26Csv, 0, rtrim(self::file('csv/n26/signed.csv')), ['lines' => 3], 'too_many_lines'],
            'csv: a field longer than the ceiling' => [Format::N26Csv, 0, self::file('csv/n26/signed.csv'), ['field' => 8], 'field_too_long'],
            'csv: the last row unended' => [Format::N26Csv, 0, rtrim(self::file('csv/n26/signed.csv')), [], 'read'],
            'csv: the last row an empty quoted cell' => [Format::N26Csv, 0, self::file('csv/n26/signed.csv') . '""', [], 'read'],
        ];
    }

    /** @return array<string, array{?Format, int, string, array<string, int>, string}> */
    private static function paypal(): array
    {
        $header = '"Datum","Tijd","Tijdzone","Naam","Omschrijving","Valuta","Bruto ","Kosten ","Netto","Saldo","Transactiereferentie","Van e-mailadres","Naam bank","Bankrekening","Reference Txn ID"';
        $row = static fn(string $event, string $currency, string $gross, string $net, string $id, string $reference): string => "\"5/1/2026\",\"10:00:00\",\"Europe/Berlin\",\"\",\"{$event}\",\"{$currency}\",\"{$gross}\",\"\",\"{$net}\",\"0,00\",\"{$id}\",\"\",\"\",\"\",\"{$reference}\"";
        $file = static fn(string ...$rows): string => implode("\n", [$header, ...$rows]) . "\n";
        $paid = 'Express Checkout-betaling';
        $converted = 'Algemene valutaomrekening';

        return [
            'paypal: a row of no event' => [Format::PaypalCsv, 0, $file($row('', 'EUR', '-1,00', '-1,00', 'T1', ''), $row($paid, 'EUR', '-2,00', '', 'T2', '')), [], 'read'],
            'paypal: days of every notation' => [Format::PaypalCsv, 0, str_replace('5/1/2026', '2026-05-01', $file($row($paid, 'EUR', '-1,00', '-1,00', 'T1', ''))) . str_replace('5/1/2026', '5/1/26', $row($paid, 'EUR', '-2,00', '-2,00', 'T2', '')), [], 'read'],
            'paypal: a net past the largest amount' => [Format::PaypalCsv, 0, $file($row($paid, 'EUR', '-9.999.999.999.999,99', '9.999.999.999.999,99', 'T1', '')), [], 'read'],
            'paypal: the wallet shown by another payment' => [Format::PaypalCsv, 0, $file(
                $row($paid, 'USD', '-44,00', '-44,00', 'T1', ''),
                $row($converted, 'USD', '44,00', '44,00', 'T2', 'T1'),
                $row($converted, 'EUR', '-40,00', '-40,00', 'T3', 'T1'),
                $row($paid, 'EUR', '-30,00', '-30,00', 'T4', ''),
                $row($converted, 'USD', '-33,00', '-33,00', 'T5', 'T4'),
            ), [], 'read'],
        ];
    }

    /** @return array<string, array{?Format, int, string, array<string, int>, string}> */
    private static function camt(): array
    {
        return [
            'camt: a file that is no XML' => [Format::Camt053, 0, self::file('mt940/structured-narrative.mt940'), [], 'not_this_format'],
            'camt: a document of another kind' => [Format::Camt053, 0, '<Foo/>', [], 'not_this_format'],
            'camt: nothing but a declaration' => [Format::Camt053, 0, "<?xml version=\"1.0\"?>\n", [], 'not_this_format'],
            'camt: a document without its message' => [Format::Camt053, 0, '<Document/>', [], 'not_this_format'],
            'camt: a transaction without an amount' => [Format::Camt053, 0, self::edited('camt/batch.xml', ['<Amt Ccy="EUR">5.00</Amt>' => '']), [], 'read'],
            'camt: a transaction in another currency' => [Format::Camt053, 0, self::edited('camt/batch.xml', ['<Amt Ccy="EUR">25.00</Amt>' => '<Amt Ccy="USD">25.00</Amt>']), [], 'read'],
            'camt: a day with something after it' => [Format::Camt053, 0, self::edited('camt/batch.xml', ['<BookgDt><Dt>2026-05-04</Dt>' => '<BookgDt><Dt>2026-05-04X</Dt>']), [], 'bad_date'],
        ];
    }

    /** @return array<string, array{?Format, int, string, array<string, int>, string}> */
    private static function xml(): array
    {
        $message = static fn(string $id): string => self::edited('camt/statement.xml', ['<MsgId>MSG-2026-04-30-0001</MsgId>' => $id]);
        $around = static fn(string $before, string $after = ''): string => $before . self::edited('camt/statement.xml', ['<?xml version="1.0" encoding="UTF-8"?>' => '']) . $after;

        return [
            'xml: references of every width' => [Format::Camt053, 0, $message('<MsgId>&#65;&#xE9;&#x800;&#x1F600;&amp;&lt;&gt;&quot;&apos;</MsgId>'), [], 'read'],
            'xml: line ends in text and attributes' => [Format::Camt053, 0, $message("<MsgId a=\"1\r\n2\r3\t4\n5\">a\r\nb\rc<![CDATA[d\r\ne]]><!-- note --><?note?></MsgId>"), [], 'read'],
            'xml: an element that closes itself' => [Format::Camt053, 0, $message('<MsgId/>'), [], 'read'],
            'xml: a character XML does not allow' => [Format::Camt053, 0, $message("<MsgId>a\x01b</MsgId>"), [], 'malformed'],
            'xml: a character XML does not allow in a comment' => [Format::Camt053, 0, $message("<MsgId><!-- \x01 --></MsgId>"), [], 'malformed'],
            'xml: a reference to a surrogate' => [Format::Camt053, 0, $message('<MsgId>&#xD800;</MsgId>'), [], 'malformed'],
            'xml: a reference to a control character' => [Format::Camt053, 0, $message('<MsgId>&#1;</MsgId>'), [], 'malformed'],
            'xml: a reference past Unicode' => [Format::Camt053, 0, $message('<MsgId>&#99999999;</MsgId>'), [], 'malformed'],
            'xml: a reference to nothing' => [Format::Camt053, 0, $message('<MsgId>&#;</MsgId>'), [], 'malformed'],
            'xml: an ampersand alone' => [Format::Camt053, 0, $message('<MsgId>a & b</MsgId>'), [], 'malformed'],
            'xml: an unended comment' => [Format::Camt053, 0, $message('<MsgId><!-- </MsgId>'), [], 'malformed'],
            'xml: the end of a CDATA section in text' => [Format::Camt053, 0, $message('<MsgId>a]]>b</MsgId>'), [], 'malformed'],
            'xml: a closing tag with more in it' => [Format::Camt053, 0, $message('<MsgId>a</MsgId x>'), [], 'malformed'],
            'xml: a closing tag of another element' => [Format::Camt053, 0, $message('<MsgId>a</Id>'), [], 'malformed'],
            'xml: attributes without space between them' => [Format::Camt053, 0, $message('<MsgId a="1"b="2">a</MsgId>'), [], 'malformed'],
            'xml: an attribute twice' => [Format::Camt053, 0, $message('<MsgId a="1" a="2">a</MsgId>'), [], 'malformed'],
            'xml: an attribute without a value' => [Format::Camt053, 0, $message('<MsgId a>a</MsgId>'), [], 'malformed'],
            'xml: an attribute without quotes' => [Format::Camt053, 0, $message('<MsgId a=1>a</MsgId>'), [], 'malformed'],
            'xml: a less-than in an attribute' => [Format::Camt053, 0, $message('<MsgId a="<">a</MsgId>'), [], 'malformed'],
            'xml: CDATA before the root' => [Format::Camt053, 0, $around('<![CDATA[x]]>'), [], 'malformed'],
            'xml: text before the root' => [Format::Camt053, 0, $around('<?xml version="1.0"?>x'), [], 'malformed'],
            'xml: a second root' => [Format::Camt053, 0, $around('', '<Document/>'), [], 'malformed'],
            'xml: an element left open' => [Format::Camt053, 0, '<Document><BkToCstmrStmt>', [], 'malformed'],
        ];
    }

    /** @return array<string, array{?Format, int, string, array<string, int>, string}> */
    private static function mt940(): array
    {
        $file = 'mt940/structured-narrative.mt940';
        $line = static fn(string $written): string => self::edited($file, [':61:2604300430D2,55NCHGNONREF//B260430000000004' => ":61:{$written}"]);
        $narrative = static fn(string $written): string => self::edited($file, [':86:Kosten betaalpakket april' => ":86:{$written}"]);

        return [
            'mt940: a line without its value date' => [Format::Mt940, 2026, $line('X'), [], 'malformed'],
            'mt940: a line without its direction' => [Format::Mt940, 2026, $line('260430X2,55'), [], 'malformed'],
            'mt940: a line without its amount' => [Format::Mt940, 2026, $line('260430D,55NCHG'), [], 'malformed'],
            'mt940: a line with more after it than it holds' => [Format::Mt940, 2026, $line('260430D2,55NCHG' . str_repeat('A', 35)), [], 'malformed'],
            'mt940: a line whose entry date the calendar lacks' => [Format::Mt940, 2026, $line('2604300230D2,55NCHG'), [], 'bad_date'],
            'mt940: a line without its type' => [Format::Mt940, 2026, $line('260430D2,55'), [], 'read'],
            'mt940: a line whose type is cut short' => [Format::Mt940, 2026, $line('260430D2,55Nab'), [], 'read'],
            'mt940: an opening balance of no direction' => [Format::Mt940, 2026, self::edited($file, [':60F:C260401' => ':60F:X260401']), [], 'no_currency'],
            'mt940: an opening balance with a letter in its day' => [Format::Mt940, 2026, self::edited($file, [':60F:C260401' => ':60F:C26AB01']), [], 'no_currency'],
            'mt940: a closing balance in another currency' => [Format::Mt940, 2026, self::edited($file, [':62F:C260430EUR' => ':62F:C260430USD']), [], 'read'],
            'mt940: balances that differ by more than the largest amount' => [Format::Mt940, 2026, self::edited($file, [
                ':60F:C260401EUR1000,00' => ':60F:C260401EUR' . self::MOST,
                ':62F:C260430EUR3100,00' => ':62F:D260430EUR' . self::MOST,
            ]), [], 'read'],
            'mt940: subfields too short or not numbered' => [Format::Mt940, 2026, $narrative('005?20EREF+E1?2?ab?21+SVWZ+Kosten'), [], 'read'],
            'mt940: a purpose of keywords and BICs alone' => [Format::Mt940, 2026, $narrative('166?20EREF+E1+ paid BIC +x BIC LUNANL2A+MREF+M1 tail'), [], 'read'],
            'mt940: a field longer than the ceiling' => [Format::Mt940, 2026, self::file($file), ['field' => 40], 'field_too_long'],
            'mt940: more lines than the ceiling' => [Format::Mt940, 2026, self::file($file), ['lines' => 3], 'too_many_lines'],
            'mt940: a line longer than the ceiling' => [Format::Mt940, 2026, self::file($file), ['line' => 20], 'line_too_long'],
        ];
    }

    /** @return array<string, array{?Format, int, string, array<string, int>, string}> */
    private static function coda(): array
    {
        $lines = explode("\n", self::file('coda/statement.cod'));
        $changed = static function (int $index, int $column, string $text, ?int $over = null) use ($lines): string {
            $lines[$index] = substr_replace($lines[$index], $text, $column - 1, $over ?? \strlen($text));

            return implode("\n", $lines);
        };
        $doubled = static function (int $index) use ($lines): string {
            array_splice($lines, $index, 0, [$lines[$index]]);

            return implode("\n", $lines);
        };
        $globalised = explode("\n", self::file('coda/globalised.cod'));
        $globalised[9] = substr_replace($globalised[9], '6', 53, 1);

        return [
            'coda: a blank line' => [Format::Coda, 2026, implode("\n", [$lines[0], '', ...\array_slice($lines, 1)]), [], 'read'],
            'coda: nothing' => [Format::Coda, 2026, '', [], 'not_this_format'],
            'coda: a Belgian IBAN' => [Format::Coda, 2026, $changed(1, 2, '2'), [], 'read'],
            'coda: a header twice' => [Format::Coda, 2026, $doubled(0), [], 'malformed'],
            'coda: an old balance twice' => [Format::Coda, 2026, $doubled(1), [], 'malformed'],
            'coda: an old balance of no account' => [Format::Coda, 2026, $changed(1, 6, str_repeat(' ', 34)), [], 'no_account'],
            'coda: information of the second article' => [Format::Coda, 2026, $changed(5, 1, '32'), [], 'read'],
            'coda: a trailer that counts in letters' => [Format::Coda, 2026, $changed(13, 17, '00001a'), [], 'malformed'],
            'coda: a movement of the fourth article' => [Format::Coda, 2026, $changed(3, 1, '24'), [], 'malformed'],
            'coda: information of the third article' => [Format::Coda, 2026, $changed(5, 1, '33'), [], 'read'],
            'coda: information of the fourth article' => [Format::Coda, 2026, $changed(5, 1, '34'), [], 'malformed'],
            'coda: an amount with a character past ASCII' => [Format::Coda, 2026, $changed(1, 44, "\u{E9}", 1), [], 'bad_amount'],
            'coda: a day with letters' => [Format::Coda, 2026, $changed(1, 59, '31ab26'), [], 'bad_date'],
            'coda: a part of a total that is not its kind' => [Format::Coda, 2026, implode("\n", $globalised), [], 'read'],
        ];
    }
}
