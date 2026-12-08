<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Tests;

use FilesystemIterator;
use Lunarlight\Statement\Format;
use Lunarlight\Statement\Options;
use Lunarlight\Statement\Reader;
use Lunarlight\Statement\Statement;
use Lunarlight\Statement\Unreadable;
use Lunarlight\Tools\Files;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\Vector;
use Lunarlight\Tools\VectorsTestCase;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;
use RecursiveDirectoryIterator;
use RecursiveIteratorIterator;
use SplFileInfo;
use ValueError;

/**
 * What an input holds is in `vectors/statement/README.md`. A vector names its file beside it,
 * and every file there is read by one.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'statement';

    /** The vector being answered, whose directory holds the file it reads. */
    private string $path = '';

    #[Override]
    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(string $path): void
    {
        $this->path = $path;
        parent::testTheVectorIsAnswered($path);
    }

    public function testEveryFileIsReadByAVector(): void
    {
        $read = [];
        foreach (self::vectors() as [$path]) {
            $input = Vector::read($path)->input;
            if ($input->text('op') === 'options') {
                continue;
            }
            $read[] = realpath(\dirname($path) . '/' . $input->text('file'));
            $input->any('op');
            $input->any('format');
            $input->any('year');
            $input->any('ceilings');
        }
        $files = [];
        foreach (new RecursiveIteratorIterator(
            new RecursiveDirectoryIterator(Files::repository('vectors/statement'), FilesystemIterator::SKIP_DOTS),
        ) as $file) {
            \assert($file instanceof SplFileInfo);
            if (!\in_array($file->getFilename(), ['README.md'], true) && $file->getExtension() !== 'json') {
                $files[] = $file->getRealPath();
            }
        }

        self::assertNotSame([], $files);
        self::assertSame([], array_values(array_diff($files, $read)));
    }

    protected function answer(Input $input): array
    {
        $op = $input->text('op');
        $named = $input->maybe('format');
        $year = $input->has('year') ? $input->number('year') : 0;
        $ceilings = (array) ($input->any('ceilings') ?? []);
        if ($op === 'options') {
            return ['ok' => self::refusal($year, $ceilings, $named)];
        }
        $format = $named === null ? null : Format::named($named);
        $bytes = Files::read(\dirname($this->path) . '/' . $input->text('file'));
        if ($op === 'detect') {
            return ['ok' => Format::detect($bytes)?->value];
        }
        try {
            $statements = Reader::read($bytes, new Options($year, $ceilings), $format);
        } catch (Unreadable $error) {
            return ['error' => $error->kind];
        }
        if ($format !== null) {
            self::assertSame(
                $format,
                Format::detect($bytes),
                "a file that reads as {$format->value} is detected as it",
            );
        }
        if ($op === 'read') {
            return [
                'ok' => array_map(
                    static fn(Statement $statement): mixed => json_decode($statement->toJson()),
                    $statements,
                ),
            ];
        }

        return ['ok' => array_map(static fn(Statement $statement): string|array => $statement->check(), $statements)];
    }

    /**
     * The message options are refused with, or null where they are taken: an empty file is read
     * with them, and what it is refused for is not the options' doing.
     *
     * @param array<array-key, mixed> $ceilings
     */
    private static function refusal(int $year, array $ceilings, ?string $format): ?string
    {
        try {
            Reader::read('', new Options($year, $ceilings), $format === null ? null : Format::named($format));
        } catch (ValueError $refused) {
            return $refused->getMessage();
        } catch (Unreadable) {
        }

        return null;
    }
}
