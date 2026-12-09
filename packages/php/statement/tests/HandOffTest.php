<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Tests;

use Closure;
use Lunarlight\Bytes\Extension;
use Lunarlight\Native\Statement\Options as NativeOptions;
use Lunarlight\Statement\Format;
use Lunarlight\Statement\Options;
use Lunarlight\Statement\Reader;
use Lunarlight\Statement\Statement;
use Lunarlight\Statement\Unreadable;
use Lunarlight\Tools\Files;
use Lunarlight\Tools\Vector;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionProperty;
use ValueError;

/**
 * A file is answered the same whichever engine reads it, to the words of a refusal and the order
 * of the keys: the extension is only faster.
 */
final class HandOffTest extends TestCase
{
    /** @return array<string, array{?Format, int, string, array<array-key, mixed>}> */
    public static function files(): array
    {
        $files = [];
        foreach (Vector::paths('statement') as $name => [$path]) {
            $input = Vector::read($path)->input;
            if ($input->text('op') === 'options') {
                continue;
            }
            $format = $input->maybe('format');
            $files[$name] = [
                $format === null ? null : Format::from($format),
                $input->has('year') ? $input->number('year') : 0,
                Files::read(\dirname($path) . '/' . $input->text('file')),
                (array) ($input->any('ceilings') ?? []),
            ];
        }

        return $files;
    }

    /** @param array<array-key, mixed> $ceilings */
    #[DataProvider('files')]
    public function testEitherEngineAnswersAFileAlike(?Format $format, int $year, string $bytes, array $ceilings): void
    {
        $answer = static function () use ($format, $year, $bytes, $ceilings): array {
            $detected = Format::detect($bytes);
            try {
                $read = Reader::read($bytes, new Options($year, $ceilings), $format);
            } catch (Unreadable $error) {
                return [$detected, $error->kind, $error->getMessage()];
            }

            return [
                $detected,
                array_map(static fn(Statement $statement): string => $statement->toJson(), $read),
                array_map(static fn(Statement $statement): array => $statement->toArray(), $read),
                array_map(static fn(Statement $statement): string|array => $statement->check(), $read),
            ];
        };

        self::assertSame(Extension::without($answer), $answer());
    }

    public function testEitherEngineRefusesACeilingThereIsNotAlike(): void
    {
        foreach (ReaderTest::wrongOptions() as [$year, $ceilings]) {
            $own = self::refusal(
                static fn(): Options => Extension::without(static fn(): Options => new Options($year, $ceilings)),
            );
            $native = Extension::answers('statement') ? self::refusal(
                static fn(): NativeOptions => new NativeOptions($year, $ceilings),
            ) : $own;

            self::assertSame($native, $own);
            self::assertSame($own, self::refusal(static fn(): Options => new Options($year, $ceilings)));
        }
    }

    public function testEitherEngineRefusesAFormatThereIsNotAlike(): void
    {
        foreach (ReaderTest::wrongFormats() as [$name]) {
            $own = self::refusal(
                static fn(): Format => Extension::without(static fn(): Format => Format::named($name)),
            );

            self::assertSame($own, self::refusal(static fn(): Format => Format::named($name)));
        }
    }

    public function testAFileTheExtensionReadsIsItsStatement(): void
    {
        $read = Reader::read(Cases::file('camt/statement.xml'), new Options(2026), Format::Camt053);
        self::assertCount(1, $read);
        $native = new ReflectionProperty(Statement::class, 'native')->getValue($read[0]);
        self::assertSame(Extension::answers('statement'), $native !== null);
    }

    /** @param Closure(): object $made */
    private static function refusal(Closure $made): string
    {
        try {
            $made();
        } catch (ValueError $error) {
            return $error->getMessage();
        }

        return 'made';
    }
}
