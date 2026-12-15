<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Csv\CsvError;
use Lunarlight\Csv\Delimiter;
use Lunarlight\Csv\Guard;
use Lunarlight\Csv\Limits;
use Lunarlight\Csv\Reading;
use Lunarlight\Csv\Row;
use Lunarlight\Csv\Writer;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;
use RuntimeException;

/**
 * Every vector under `vectors/csv/`, answered by the extension's classes as the crate's own runner
 * answers it. A case's kind is told by its directories, `read/`, `write/` and `guard/`; the shapes
 * are written at the head of `crates/lunarlight-csv/tests/vectors.rs`.
 */
final class CsvVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'csv';

    protected function answer(Input $input): array
    {
        $case = (string) $this->dataName();

        return match (true) {
            str_starts_with($case, 'read/') => self::read($input),
            str_starts_with($case, 'write/') => ['ok' => self::written($input)],
            str_starts_with($case, 'guard/') => ['ok' => self::guard($input)],
            default => throw new RuntimeException("no kind of case {$case}"),
        };
    }

    /** @return array<string, mixed> */
    private static function read(Input $input): array
    {
        $reading = new Reading();
        $delimiter = $input->maybe('delimiter');
        $reading = $delimiter === null ? $reading : $reading->delimiter(Delimiter::from($delimiter));
        $reading = $input->any('windows_1252') === true ? $reading->windows1252() : $reading;
        if ($input->has('limits')) {
            $reading = $reading->limits(self::limits($input->object('limits')));
        }
        $text = $input->maybe('text');
        $hex = $input->maybe('hex');
        try {
            $table = match (true) {
                $text !== null && $hex === null => $reading->text($text),
                $text === null && $hex !== null => $reading->read((string) hex2bin($hex)),
                default => throw new RuntimeException('the vector holds its file as text or as hex'),
            };
        } catch (CsvError $refused) {
            $answer = ['error' => $refused->kind()];
            if ($refused->fileLine !== null) {
                $answer['line'] = $refused->fileLine;
            }
            if ($refused->at !== null) {
                $answer['at'] = $refused->at;
            }

            return $answer;
        }

        return ['ok' => [
            'delimiter' => $table->delimiter->value,
            'encoding' => $table->encoding,
            'marked' => $table->marked,
            'rows' => array_map(
                static fn(Row $row): array => ['line' => $row->line, 'cells' => $row->cells()],
                $table->rows(),
            ),
        ]];
    }

    /** The limits a vector sets, each the default where it sets none. */
    private static function limits(Input $bounds): Limits
    {
        $limits = new Limits();
        $limits = $bounds->has('bytes') ? $limits->bytes($bounds->number('bytes')) : $limits;
        $limits = $bounds->has('rows') ? $limits->rows($bounds->number('rows')) : $limits;
        $limits = $bounds->has('row_bytes') ? $limits->rowBytes($bounds->number('row_bytes')) : $limits;
        $limits = $bounds->has('cells') ? $limits->cells($bounds->number('cells')) : $limits;
        $limits = $bounds->has('file_cells') ? $limits->fileCells($bounds->number('file_cells')) : $limits;

        return $bounds->has('cell_bytes') ? $limits->cellBytes($bounds->number('cell_bytes')) : $limits;
    }

    private static function written(Input $input): string
    {
        $delimiter = $input->maybe('delimiter');
        $writer = new Writer()->delimiter($delimiter === null ? Delimiter::Comma : Delimiter::from($delimiter));
        $written = '';
        foreach ($input->list('rows') as $row) {
            if (!\is_array($row)) {
                throw new RuntimeException('a row is a list of cells');
            }
            $written .= $writer->row(array_map(
                static fn(mixed $cell): string => \is_string($cell)
                    ? $cell
                    : throw new RuntimeException('a cell is text'),
                $row,
            ));
        }

        return $written;
    }

    /** @return array<string, string> */
    private static function guard(Input $input): array
    {
        $cell = $input->text('cell');
        $guarded = Guard::guarded($cell);
        if (Guard::unguarded($guarded) !== $cell) {
            throw new RuntimeException('the guard does not come off again');
        }

        return ['guarded' => $guarded, 'unguarded' => Guard::unguarded($cell)];
    }
}
