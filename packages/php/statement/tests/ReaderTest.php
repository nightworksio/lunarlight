<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Tests;

use Lunarlight\Statement\Format;
use Lunarlight\Statement\Options;
use Lunarlight\Statement\Reader;
use Lunarlight\Statement\Statement;
use Lunarlight\Statement\Unreadable;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ValueError;

/** What the public classes promise beyond what the vectors hold. */
final class ReaderTest extends TestCase
{
    public function testAnOptionTakesTheDefaultOfEveryLimitItDoesNotName(): void
    {
        self::assertSame(
            [
                'bytes' => 16_777_216,
                'line' => 65_536,
                'lines' => 100_000,
                'field' => 16_384,
                'entries' => 20_000,
                'depth' => 7,
                'cells' => 16_384,
                'file_cells' => 1_048_576,
            ],
            new Options(2026, ['depth' => 7])->limits,
        );
        self::assertSame(2026, new Options(2026)->year);
        self::assertSame(Options::EARLIEST_YEAR, new Options(-32_768)->year);
        self::assertSame(Options::LATEST_YEAR, new Options(32_767)->year);
        self::assertSame(0, new Options(0, ['bytes' => 0])->limits['bytes']);
    }

    /** @return array<string, array{int, array<array-key, mixed>, string}> */
    public static function wrongOptions(): array
    {
        return [
            'a year before the earliest' => [-32_769, [], 'the year is outside what a reader reads'],
            'a year after the latest' => [32_768, [], 'the year is outside what a reader reads'],
            'a limit below zero' => [2026, ['depth' => -1], 'a limit is a whole number of zero or more'],
            'a limit of text' => [2026, ['depth' => '7'], 'a limit is a whole number of zero or more'],
            'a limit of a fraction' => [2026, ['depth' => 7.0], 'a limit is a whole number of zero or more'],
            'a limit there is not, of no whole number' => [
                2026,
                ['width' => -1],
                'a limit is a whole number of zero or more',
            ],
            'a limit there is not' => [2026, ['width' => 1], 'there is no limit "width"'],
            'a limit by a number' => [2026, [1], 'there is no limit "0"'],
            'a limit with what is escaped' => [
                2026,
                ["a\"\\\t\n\r\0\x01\u{85}\u{E9}" => 1],
                'there is no limit "a\"\\\\\t\n\r\0\u{1}\u{85}' . "\u{E9}\"",
            ],
            'a limit that is no UTF-8' => [2026, ["\xFF" => 1], "there is no limit \"\u{FFFD}\""],
            'a limit with what shows as nothing' => [
                2026,
                ["\u{301}x\u{301} \u{A0}\u{200B}\u{E000}\u{2028}\u{FEFF}\x7F" => 1],
                'there is no limit "\u{301}x\u{301} \u{a0}\u{200b}\u{e000}\u{2028}\u{feff}\u{7f}"',
            ],
        ];
    }

    /** @param array<array-key, mixed> $limits */
    #[DataProvider('wrongOptions')]
    public function testAnOptionThatCannotBeIsRefused(int $year, array $limits, string $message): void
    {
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage($message);

        new Options($year, $limits);
    }

    public function testAFormatIsTakenByItsName(): void
    {
        foreach (Format::cases() as $format) {
            self::assertSame($format, Format::named($format->value));
        }
    }

    /** @return array<string, array{string, string}> */
    public static function wrongFormats(): array
    {
        return [
            'a name in capitals' => ['MT940', 'there is no format "MT940"; did you mean "mt940"?'],
            'a slip of a name' => ['paypal_csv', 'there is no format "paypal_csv"; did you mean "paypal-csv"?'],
            'a name near none' => ['pdf', 'there is no format "pdf"'],
            'no name' => ['', 'there is no format ""'],
            'a name with what is escaped' => [
                "mt940\n\u{200B}\"\\\x07",
                'there is no format "mt940\n\u{200b}\"\\\\\u{7}"',
            ],
        ];
    }

    #[DataProvider('wrongFormats')]
    public function testAFormatThereIsNotIsRefused(string $name, string $message): void
    {
        $this->expectException(ValueError::class);
        $this->expectExceptionMessageMatches('/^' . preg_quote($message, '/') . '$/');

        Format::named($name);
    }

    public function testAFileOfNoFormatIsRefused(): void
    {
        try {
            Reader::read("nothing a bank writes\n", new Options(2026));
            self::fail('it was read');
        } catch (Unreadable $error) {
            self::assertSame('not_this_format', $error->kind);
            self::assertSame('the file is not the format it was read as', $error->getMessage());
        }
    }

    public function testARefusalSaysWhereAndNeverWhat(): void
    {
        try {
            Reader::read(Cases::file('csv/n26/row-cut-short.csv'), new Options(2026), Format::N26Csv);
            self::fail('it was read');
        } catch (Unreadable $error) {
            self::assertSame('ragged_row', $error->kind);
            self::assertMatchesRegularExpression('/\bline [0-9]+\b/', $error->getMessage());
        }
    }

    public function testAFileWhoseStartCannotBeReadAsCsvIsOfNoFormat(): void
    {
        self::assertNull(Format::detect("\"a quote that is never closed\n"));
    }

    public function testAStatementIsWrittenWithEveryKeyInTheOrderOfTheModel(): void
    {
        [$statement] = Reader::read(Cases::file('mt940/structured-narrative.mt940'), new Options(2026));
        $written = $statement->toArray();

        self::assertSame(
            ['account', 'id', 'sequence', 'period', 'opening', 'closing', 'entries', 'remarks'],
            array_keys($written),
        );
        self::assertIsArray($written['entries']);
        self::assertIsArray($written['entries'][3]);
        self::assertSame(
            [
                'booked', 'value_date', 'amount', 'direction', 'settled', 'counterparty', 'remittance', 'end_to_end_id',
                'bank_reference', 'kind', 'raw',
            ],
            array_keys($written['entries'][3]),
        );
        self::assertSame($written, json_decode($statement->toJson(), true, flags: JSON_THROW_ON_ERROR));
        self::assertSame('balanced', $statement->check());
    }

    public function testARawOfNothingIsAnEmptyArrayAndInJsonAnEmptyObject(): void
    {
        [$statement] = Reader::read(Cases::file('paypal/nl/foreign-currency.csv'), new Options(2026));
        $entries = $statement->toArray()['entries'];

        self::assertIsArray($entries);
        self::assertContains([], array_column($entries, 'raw'));
        self::assertStringContainsString('"raw":{}', $statement->toJson());
        self::assertSame($statement->toArray(), json_decode($statement->toJson(), true, flags: JSON_THROW_ON_ERROR));
    }

    public function testJsonIsWrittenAsEveryLanguageWritesIt(): void
    {
        $bytes = str_replace(
            'Fietsenwinkel Trapper',
            "a/b \u{2028} \u{E9} \x1F \x7F \"",
            Cases::file('csv/n26/signed.csv'),
        );
        [$statement] = Reader::read($bytes, new Options(2026), Format::N26Csv);

        self::assertStringContainsString("\"name\":\"a/b \u{2028} \u{E9} \\u001f \x7F \\\"\"", $statement->toJson());
    }

    /** @return array<string, array{Format, string, string|array<string, mixed>}> */
    public static function verdicts(): array
    {
        $mt940 = Cases::file('mt940/structured-narrative.mt940');

        return [
            'balanced' => [Format::Mt940, $mt940, 'balanced'],
            'unbalanced' => [
                Format::Mt940,
                str_replace(':62F:C260430EUR3100,00', ':62F:C260430EUR3100,50', $mt940),
                ['unbalanced' => ['difference' => ['minor' => 50, 'currency' => 'EUR']]],
            ],
            'no opening' => [Format::N26Csv, Cases::file('csv/n26/signed.csv'), ['unchecked' => 'no_opening']],
            'no closing' => [Format::Mt940, str_replace(':62F:', ':62X:', $mt940), ['unchecked' => 'no_closing']],
            'in other currencies' => [
                Format::Mt940,
                str_replace(':62F:C260430EUR', ':62F:C260430USD', $mt940),
                ['unchecked' => 'currencies'],
            ],
            'past the largest amount' => [
                Format::Mt940,
                str_replace(
                    [':60F:C260401EUR1000,00', ':62F:C260430EUR3100,00'],
                    [':60F:C260401EUR9999999999999,99', ':62F:D260430EUR9999999999999,99'],
                    $mt940,
                ),
                ['unchecked' => 'out_of_range'],
            ],
        ];
    }

    /** @param string|array<string, mixed> $verdict */
    #[DataProvider('verdicts')]
    public function testAStatementIsChecked(Format $format, string $bytes, string|array $verdict): void
    {
        $read = Reader::read($bytes, new Options(2026), $format);

        self::assertSame(
            [$verdict],
            array_map(static fn(Statement $statement): string|array => $statement->check(), $read),
        );
    }
}
