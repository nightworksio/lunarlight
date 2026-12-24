<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Prose\Prose;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;
use RuntimeException;
use stdClass;

/**
 * Every vector under `vectors/prose/`, as the crate's `tests/vectors.rs` describes them: what
 * each text is, by {@see Prose::kind()}, with the style of an identifier by {@see Prose::style()}
 * and what a pattern writes by {@see Prose::pattern()} after a colon. A vector holds `texts`,
 * answered under each text, or `built`, texts written as their pieces and answered in their order,
 * and may set `thresholds` beside either.
 */
final class ProseVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'prose';

    protected function answer(Input $input): array
    {
        $thresholds = $input->object('thresholds');
        $is = static function (string $text) use ($thresholds): string {
            $kind = Prose::kind(
                $text,
                $thresholds->has('least_letters') ? $thresholds->number('least_letters') : null,
                $thresholds->has('least_words') ? $thresholds->number('least_words') : null,
                $thresholds->has('least_letter_share') ? (float) $thresholds->real('least_letter_share') : null,
            );
            $more = Prose::style($text) ?? Prose::pattern($text);

            return $more === null ? $kind : "{$kind}:{$more}";
        };
        if ($input->has('texts') === $input->has('built')) {
            throw new RuntimeException('a vector holds `texts` or `built`, and not both');
        }
        if ($input->has('built')) {
            return ['ok' => array_map(
                static fn(mixed $pieces): string => $is(self::built($pieces)),
                $input->list('built'),
            )];
        }
        // An object, and not an array: a text of digits alone would be a key that is a number.
        $answers = new stdClass();
        foreach ($input->texts('texts') as $text) {
            $answers->{$text} = $is($text);
        }

        return ['ok' => $answers];
    }

    /** The text a vector builds: every piece, `[piece, times]`, that many times over, in order. */
    private static function built(mixed $pieces): string
    {
        if (!\is_array($pieces)) {
            throw new RuntimeException('a built text is a list of pieces');
        }
        $text = '';
        foreach ($pieces as $piece) {
            [$repeated, $times] = \is_array($piece) ? [$piece[0] ?? null, $piece[1] ?? null] : [null, null];
            if (!\is_string($repeated) || !\is_int($times)) {
                throw new RuntimeException('a piece is a text and how many times it is written');
            }
            $text .= str_repeat($repeated, $times);
        }

        return $text;
    }
}
