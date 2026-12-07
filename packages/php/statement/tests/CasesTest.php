<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Tests;

use Lunarlight\Statement\Format;
use Lunarlight\Statement\Options;
use Lunarlight\Statement\Reader;
use Lunarlight\Statement\Unreadable;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/** Each file of {@see Cases} is read, or refused, as its case says. */
final class CasesTest extends TestCase
{
    /** @return array<string, array{?Format, int, string, array<string, int>, string}> */
    public static function cases(): array
    {
        return Cases::all();
    }

    /** @param array<string, int> $ceilings */
    #[DataProvider('cases')]
    public function testTheFileIsAnsweredAsItsCaseSays(?Format $format, int $year, string $bytes, array $ceilings, string $expected): void
    {
        try {
            Reader::read($bytes, new Options($year, $ceilings), $format);
            $answered = 'read';
        } catch (Unreadable $error) {
            $answered = $error->kind;
        }

        self::assertSame($expected, $answered);
    }
}
