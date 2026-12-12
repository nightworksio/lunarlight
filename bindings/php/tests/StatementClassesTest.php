<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Exception;
use Lunarlight\Native\Statement\Format;
use Lunarlight\Native\Statement\Options;
use Lunarlight\Native\Statement\Reader;
use Lunarlight\Native\Statement\Unreadable;
use Lunarlight\Tests\Support\Files;
use Lunarlight\Tests\Support\Vector;
use PHPUnit\Framework\TestCase;

/**
 * The extension's statement classes beyond what the vectors ask: the formats it names, a
 * statement as PHP's arrays, and a refusal that cannot be serialised.
 */
final class StatementClassesTest extends TestCase
{
    public function testEveryFormatIsNamedOnceAndByTheNameItIsAskedFor(): void
    {
        $names = Format::names();
        self::assertNotSame([], $names);
        self::assertSame($names, array_values(array_unique($names)));
        foreach ($names as $name) {
            self::assertSame($name, Format::named($name));
        }
        foreach (Vector::paths('statement') as [$path]) {
            $format = Vector::read($path)->input->maybe('format');
            if ($format !== null && !str_starts_with(Vector::kindOf('statement', $path), 'options')) {
                self::assertContains($format, $names, $path);
            }
        }
    }

    public function testAStatementAsAnArrayIsItsJsonAsPhpDecodesIt(): void
    {
        $path = Files::repository('vectors/statement/camt/batch.json');
        $input = Vector::read($path)->input;
        $bytes = Files::read(\dirname($path) . '/' . $input->text('file'));
        $statements = Reader::read($bytes, new Options($input->number('year')), $input->maybe('format'));
        self::assertNotSame([], $statements);
        foreach ($statements as $statement) {
            self::assertSame(json_decode($statement->toJson(), true), $statement->toArray());
        }
    }

    public function testARefusalCannotBeSerialised(): void
    {
        try {
            Reader::read('<', new Options(2026), 'camt053');
            self::fail('it was taken');
        } catch (Unreadable $refusal) {
            try {
                serialize($refusal);
                self::fail('it was serialised');
            } catch (Exception $said) {
                self::assertSame('Serialization of \'' . $refusal::class . '\' is not allowed', $said->getMessage());
            }
        }
    }
}
