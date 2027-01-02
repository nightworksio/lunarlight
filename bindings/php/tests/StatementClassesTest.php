<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Exception;
use Lunarlight\Statement\Format;
use Lunarlight\Statement\Options;
use Lunarlight\Statement\Reader;
use Lunarlight\Statement\Unreadable;
use Lunarlight\Tests\Support\Files;
use Lunarlight\Tests\Support\Said;
use Lunarlight\Tests\Support\Vector;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use UnexpectedValueException;
use ValueError;

/**
 * The extension's statement classes beyond what the vectors ask: the formats it names, a
 * statement as PHP's arrays, and a refusal that extends what it extends in every language and
 * cannot be made or serialised.
 */
final class StatementClassesTest extends TestCase
{
    public function testEveryFormatIsACaseNamedByItsValue(): void
    {
        foreach (Format::cases() as $format) {
            self::assertSame($format, Format::named($format->value));
        }
        foreach (Vector::paths('statement') as [$path]) {
            $format = Vector::read($path)->input->maybe('format');
            if ($format !== null && !str_starts_with(Vector::kindOf('statement', $path), 'options')) {
                self::assertSame($format, Format::from($format)->value, $path);
            }
        }
    }

    public function testANameThereIsNotIsRefusedInTheWordsOfEveryLanguage(): void
    {
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage('there is no format "paypal_csv"; did you mean "paypal-csv"?');
        Format::named('paypal_csv');
    }

    public function testAStatementAsAnArrayIsItsJsonAsPhpDecodesIt(): void
    {
        $path = Files::repository('vectors/statement/camt/batch.json');
        $input = Vector::read($path)->input;
        $bytes = Files::read(\dirname($path) . '/' . $input->text('file'));
        $format = $input->maybe('format');
        $statements = Reader::read(
            $bytes,
            new Options($input->number('year')),
            $format === null ? null : Format::from($format),
        );
        self::assertNotSame([], $statements);
        foreach ($statements as $statement) {
            self::assertSame(json_decode($statement->toJson(), true), $statement->toArray());
        }
    }

    public function testARefusalIsAnUnexpectedValueOnlyTheExtensionMakes(): void
    {
        $refusal = self::refusal();
        self::assertSame(UnexpectedValueException::class, get_parent_class($refusal));
        self::assertTrue(new ReflectionClass(Unreadable::class)->isFinal());
        self::assertFalse(new ReflectionClass(Unreadable::class)->getConstructor()?->isPublic());
    }

    public function testARefusalSaysItsMessageByItsKind(): void
    {
        $refusal = self::refusal();
        self::assertContains("statement.kind.{$refusal->reason}", Said::ids($refusal->said()));
    }

    public function testARefusalCannotBeSerialised(): void
    {
        $refusal = self::refusal();
        try {
            serialize($refusal);
            self::fail('it was serialised');
        } catch (Exception $said) {
            self::assertSame('Serialization of \'' . $refusal::class . '\' is not allowed', $said->getMessage());
        }
    }

    /** The refusal of a file that is no CAMT. */
    private static function refusal(): Unreadable
    {
        try {
            Reader::read('<', new Options(2026), Format::Camt053);
        } catch (Unreadable $refusal) {
            return $refusal;
        }
        self::fail('it was taken');
    }
}
