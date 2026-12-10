<?php

declare(strict_types=1);

namespace Lunarlight\Csv\Tests;

use Lunarlight\Csv\CsvError;
use Lunarlight\Csv\Delimiter;
use Lunarlight\Csv\Guard;
use Lunarlight\Csv\Limits;
use Lunarlight\Csv\Reading;
use Lunarlight\Csv\Row;
use Lunarlight\Csv\Writer;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;
use RuntimeException;

/**
 * Every vector of `vectors/csv/`, whose shapes are written at the head of
 * `crates/lunarlight-csv/tests/vectors.rs`. A case's kind is told by its directory.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'csv';

    protected function answer(Input $input): array
    {
        return match ($this->kind()) {
            'read' => self::read($input),
            'write' => ['ok' => self::write($input)],
            'guard' => ['ok' => self::guard($input->text('cell'))],
            default => throw new RuntimeException("no kind of case {$this->kind()}"),
        };
    }

    /** @return array<string, mixed> */
    private static function read(Input $input): array
    {
        $reading = new Reading();
        $delimiter = $input->maybe('delimiter');
        if ($delimiter !== null) {
            $reading = $reading->delimiter(Delimiter::from($delimiter));
        }
        if ($input->any('windows_1252') === true) {
            $reading = $reading->windows1252();
        }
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
            return array_filter(
                ['error' => $refused->kind(), 'line' => $refused->line(), 'at' => $refused->at()],
                static fn(mixed $place): bool => $place !== null,
            );
        }

        return ['ok' => [
            'delimiter' => $table->delimiter()->value,
            'encoding' => $table->encoding()->value,
            'marked' => $table->marked(),
            'rows' => array_map(
                static fn(Row $row): array => ['line' => $row->line, 'cells' => $row->cells()],
                $table->rows(),
            ),
        ]];
    }

    private static function limits(Input $set): Limits
    {
        $limits = new Limits();
        if ($set->has('bytes')) {
            $limits = $limits->bytes($set->number('bytes'));
        }
        if ($set->has('rows')) {
            $limits = $limits->rows($set->number('rows'));
        }
        if ($set->has('row_bytes')) {
            $limits = $limits->rowBytes($set->number('row_bytes'));
        }
        if ($set->has('cells')) {
            $limits = $limits->cells($set->number('cells'));
        }
        if ($set->has('file_cells')) {
            $limits = $limits->fileCells($set->number('file_cells'));
        }
        if ($set->has('cell_bytes')) {
            $limits = $limits->cellBytes($set->number('cell_bytes'));
        }

        return $limits;
    }

    private static function write(Input $input): string
    {
        $writer = new Writer(Delimiter::from($input->maybe('delimiter') ?? ','));
        $written = '';
        foreach ($input->list('rows') as $row) {
            self::assertIsArray($row);
            $written .= $writer->row(array_map(
                static fn(mixed $cell): string => \is_string($cell)
                    ? $cell
                    : throw new RuntimeException('a cell is a text'),
                $row,
            ));
        }

        return $written;
    }

    /** @return array{guarded: string, unguarded: string} */
    private static function guard(string $cell): array
    {
        $guarded = Guard::guarded($cell);
        self::assertSame($cell, Guard::unguarded($guarded), 'the guard comes off again');

        return ['guarded' => $guarded, 'unguarded' => Guard::unguarded($cell)];
    }
}
