<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Native\Statement\Format;
use Lunarlight\Native\Statement\Options;
use Lunarlight\Native\Statement\Reader;
use Lunarlight\Native\Statement\Statement;
use Lunarlight\Native\Statement\Unreadable;
use Lunarlight\Tools\Files;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;
use ValueError;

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
        $year = $input->has('year') ? $input->number('year') : 0;
        $ceilings = (array) ($input->any('ceilings') ?? []);
        if ($op === 'options') {
            return ['ok' => self::refusal($year, $ceilings, $format)];
        }
        $bytes = Files::read(\dirname($this->path) . '/' . $input->text('file'));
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
            return [
                'ok' => array_map(
                    static fn(Statement $statement): mixed => json_decode($statement->toJson()),
                    $statements,
                ),
            ];
        }

        return ['ok' => array_map(static fn(Statement $statement): mixed => $statement->check(), $statements)];
    }

    /**
     * The message options are refused with, or null where they are taken: an empty file is read
     * with them, and what it is refused for is not the options' doing. A format that is refused
     * is refused by `Format::named` in the same words, and is asked about only where the year
     * and the ceilings are taken.
     *
     * @param array<array-key, mixed> $ceilings
     */
    private static function refusal(int $year, array $ceilings, ?string $format): ?string
    {
        try {
            $options = new Options($year, $ceilings);
        } catch (ValueError $refused) {
            // The options are looked at before the format, which is then not asked about.
            return $refused->getMessage();
        }
        try {
            Reader::read('', $options, $format);
            $said = null;
        } catch (ValueError $refused) {
            $said = $refused->getMessage();
        } catch (Unreadable) {
            $said = null;
        }
        if ($format !== null) {
            try {
                self::assertSame($format, Format::named($format));
            } catch (ValueError $refused) {
                self::assertSame($said, $refused->getMessage());
            }
        }

        return $said;
    }
}
