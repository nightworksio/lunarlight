<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Shown\Shown;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;

/**
 * Every vector under `vectors/shown/`, a list of texts and how each is written, as the crate's
 * `tests/vectors.rs` describes them: under the name of what is asked, the texts, or the columns
 * they are held to and the texts.
 */
final class ShownVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'shown';

    protected function answer(Input $input): array
    {
        foreach (['within', 'wrapped'] as $asked) {
            if ($input->has($asked)) {
                $held = $input->object($asked);
                $columns = $held->number('columns');

                $texts = $held->texts('texts');
                $middle = $held->any('middle') === true;
                $whole = $held->any('whole') === true;
                $mark = $held->maybe('mark');

                return self::answers($texts, match ($asked) {
                    'within' => static fn(string $text): string => Shown::within($text, $columns, $middle, $mark),
                    'wrapped' => static fn(string $text): array => Shown::wrapped($text, $columns, $whole),
                });
            }
        }

        return match (true) {
            $input->has('shown_lines') => self::answers($input->texts('shown_lines'), Shown::lines(...)),
            $input->has('shown_bytes') => self::answers(
                $input->texts('shown_bytes'),
                static fn(string $hex): string => Shown::bytes((string) hex2bin($hex)),
            ),
            $input->has('columns') => self::answers($input->texts('columns'), Shown::columns(...)),
            $input->has('default_ignorable') => self::answers(
                $input->texts('default_ignorable'),
                Shown::isDefaultIgnorable(...),
            ),
            default => self::answers($input->texts('shown'), Shown::value(...)),
        };
    }

    /**
     * What `show` answers of each of `texts`, under the text.
     *
     * @param list<string> $texts
     * @param Closure(string): mixed $show
     * @return array{ok: array<string, mixed>}
     */
    private static function answers(array $texts, Closure $show): array
    {
        $answers = [];
        foreach ($texts as $text) {
            $answers[$text] = $show($text);
        }

        return ['ok' => $answers];
    }
}
