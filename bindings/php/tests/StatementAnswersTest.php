<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Statement\Format;
use Lunarlight\Statement\Options;
use Lunarlight\Statement\Reader;
use Lunarlight\Statement\Statement;
use Lunarlight\Statement\Unreadable;
use Lunarlight\Tests\Support\Files;
use PHPUnit\Framework\TestCase;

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

        self::assertSame([2026, ['bytes' => 4093, 'depth' => 17]], [$options->year, $options->limits]);
        self::assertSame([-32_768, []], [new Options(-32_768)->year, new Options(-32_768)->limits]);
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

    public function testARefusalSaysItsKindAndWhereAndNeverWhat(): void
    {
        try {
            self::read('entry-before-account.mt940');
            self::fail('it was taken');
        } catch (Unreadable $refusal) {
            self::assertSame('no_account', $refusal->kind);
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
}
