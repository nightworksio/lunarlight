<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Native\Statement\Format;
use Lunarlight\Native\Statement\Options;
use Lunarlight\Native\Statement\Reader;
use Lunarlight\Native\Statement\Statement;
use Lunarlight\Native\Statement\Unbalanced;
use Lunarlight\Native\Statement\Unreadable;
use Lunarlight\Tools\Files;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;

/**
 * Every vector under `vectors/statement/`, answered by the extension's classes as the
 * crate's own runner answers it. A vector names its file beside it.
 */
final class StatementVectorsTest extends VectorsTestCase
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

    protected function answer(Input $input): array
    {
        $op = $input->text('op');
        $format = $input->maybe('format');
        $bytes = Files::read(\dirname($this->path) . '/' . $input->text('file'));
        $year = $input->has('year') ? $input->number('year') : 0;
        $ceilings = (array) ($input->any('ceilings') ?? []);
        if ($op === 'detect') {
            return ['ok' => Format::detect($bytes)];
        }
        try {
            $statements = Reader::read($bytes, new Options($year, $ceilings), $format);
        } catch (Unreadable $error) {
            return ['error' => $error->kind];
        }
        if ($format !== null) {
            self::assertSame($format, Format::detect($bytes), "a file that reads as {$format} is detected as it");
        }
        if ($op === 'read') {
            return ['ok' => array_map(static fn(Statement $statement): mixed => json_decode($statement->toJson()), $statements)];
        }

        return ['ok' => array_map(self::verdict(...), $statements)];
    }

    private static function verdict(Statement $statement): mixed
    {
        try {
            return $statement->check();
        } catch (Unbalanced $unbalanced) {
            self::assertSame('unbalanced', $unbalanced->kind);

            return ['unbalanced' => ['difference' => $unbalanced->difference]];
        }
    }
}
