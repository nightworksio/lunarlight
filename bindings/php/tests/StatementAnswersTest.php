<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use ArgumentCountError;
use Lunarlight\Statement\Format;
use Lunarlight\Statement\Options;
use Lunarlight\Statement\Reader;
use Lunarlight\Statement\Statement;
use Lunarlight\Statement\Unreadable;
use Lunarlight\Tests\Support\Files;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\TestCase;
use ReflectionClassConstant;
use ReflectionMethod;
use ValueError;

/**
 * What each of the extension's statement classes answers, held to the value: the year and the
 * limits options keep, the format a file is detected as and the one a name names, what a
 * statement and its check say, and the kind and the words of a refusal, each with a value no
 * default holds, so that a method that answered anything else would be told apart.
 */
final class StatementAnswersTest extends TestCase
{
    public function testOptionsKeepTheYearAndTheLimitsTheyAreGiven(): void
    {
        $options = new Options(2026, ['bytes' => 4093, 'depth' => 17]);
        $defaults = self::sorted(self::table('LIMITS'));

        self::assertSame(2026, $options->year);
        self::assertSame(
            self::sorted(['bytes' => 4093, 'depth' => 17] + $defaults),
            self::sorted($options->limits),
        );
        self::assertSame(-32_768, new Options(-32_768)->year);
        self::assertSame($defaults, self::sorted(new Options(-32_768)->limits));
    }

    public function testTheYearsAReaderReadsInAreTheCratesOwn(): void
    {
        self::assertSame(
            [self::table('EARLIEST_YEAR'), self::table('LATEST_YEAR')],
            [
                new ReflectionClassConstant(Options::class, 'EARLIEST_YEAR')->getValue(),
                new ReflectionClassConstant(Options::class, 'LATEST_YEAR')->getValue(),
            ],
        );
        new Options(Options::LATEST_YEAR);
        $this->expectException(ValueError::class);
        new Options(Options::LATEST_YEAR + 1);
    }

    public function testAFileIsDetectedAsItsFormatAndANameNamesItsOwn(): void
    {
        self::assertSame(Format::Mt940, Format::detect(self::mt940('unbalanced.mt940')));
        self::assertNull(Format::detect('a letter, and no statement'));
        self::assertSame(Format::RevolutCsv, Format::named('revolut-csv'));
    }

    public function testAStatementSaysWhatItHoldsAndWhatItsCheckFound(): void
    {
        [$statement] = self::read('unbalanced.mt940');

        self::assertSame(
            ['unbalanced' => ['difference' => ['minor' => -100, 'currency' => 'EUR']]],
            $statement->check(),
        );
        $written = json_decode($statement->toJson(), true);
        self::assertIsArray($written);
        self::assertSame($written, $statement->toArray());
        self::assertIsArray($written['account']);
        self::assertIsArray($written['closing']);
        self::assertSame(
            ['NL45LUNA0000000001', ['minor' => 9150, 'currency' => 'EUR'], 2],
            [$written['account']['number'], $written['closing']['amount'], \count((array) $written['entries'])],
        );
    }

    public function testAFormatIsNamedOrDetectedOfOneArgument(): void
    {
        foreach (['named', 'detect'] as $name) {
            try {
                // Called as reflection calls it, which hands the arguments on as any call does.
                new ReflectionMethod(Format::class, $name)->invoke(null);
                self::fail("Format::{$name}() took no argument");
            } catch (ArgumentCountError $refused) {
                self::assertSame(
                    Format::class . "::{$name}() expects exactly 1 argument, 0 given",
                    $refused->getMessage(),
                );
            }
        }
    }

    public function testARefusalSaysItsKindAndWhereAndNeverWhat(): void
    {
        try {
            self::read('entry-before-account.mt940');
            self::fail('it was taken');
        } catch (Unreadable $refusal) {
            self::assertSame('no_account', $refusal->reason);
            self::assertNotSame('', $refusal->getMessage());
            self::assertStringNotContainsString(':61:', $refusal->getMessage());
        }
    }

    /** @return list<Statement> */
    private static function read(string $file): array
    {
        return Reader::read(self::mt940($file), new Options(2026, ['entries' => 9001]), Format::Mt940);
    }

    private static function mt940(string $file): string
    {
        return Files::read(Files::repository('vectors/statement/mt940/' . $file));
    }

    /** What the statement crate's tables hold under `name`. */
    private static function table(string $name): mixed
    {
        $tables = Tables::of('statement');
        self::assertArrayHasKey($name, $tables);

        return $tables[$name];
    }

    /**
     * `limits` by name, so that two are compared whatever order each was written in.
     *
     * @return array<array-key, mixed>
     */
    private static function sorted(mixed $limits): array
    {
        self::assertIsArray($limits);
        ksort($limits);

        return $limits;
    }
}
