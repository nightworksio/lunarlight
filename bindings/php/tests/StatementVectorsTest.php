<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Statement\Format;
use Lunarlight\Statement\Options;
use Lunarlight\Statement\Reader;
use Lunarlight\Statement\Statement;
use Lunarlight\Statement\Unreadable;
use Lunarlight\Tests\Support\Files;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;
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
        $limits = (array) ($input->any('limits') ?? []);
        if ($op === 'options') {
            return ['ok' => self::refusal($year, $limits, $format)];
        }
        $bytes = Files::read(\dirname($this->path) . '/' . $input->text('file'));
        if ($op === 'detect') {
            return ['ok' => Format::detect($bytes)?->value];
        }
        $named = $format === null ? null : Format::named($format);
        try {
            $statements = Reader::read($bytes, new Options($year, $limits), $named);
        } catch (Unreadable $error) {
            return ['error' => $error->reason];
        }
        if ($named !== null) {
            self::assertSame($named, Format::detect($bytes), "a file that reads as {$format} is detected as it");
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
     * The message options are refused with, or null where they are taken. A format is named by its
     * case, so one there is not is refused by `Format::named`, and is asked about only where the
     * year and the limits are taken; an empty file is then read with what they name, and what it
     * is refused for is not the options' doing.
     *
     * @param array<array-key, mixed> $limits
     */
    private static function refusal(int $year, array $limits, ?string $format): ?string
    {
        try {
            $options = new Options($year, $limits);
            $named = $format === null ? null : Format::named($format);
        } catch (ValueError $refused) {
            return $refused->getMessage();
        }
        self::assertSame($year, $options->year);
        self::assertSame($format, $named?->value);
        try {
            Reader::read('', $options, $named);
        } catch (Unreadable) {
            // An empty file is refused as one, whatever the options.
        }

        return null;
    }
}
