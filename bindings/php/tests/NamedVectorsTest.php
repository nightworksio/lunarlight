<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Named\Budget;
use Lunarlight\Named\Casing;
use Lunarlight\Named\Nearest;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;
use RuntimeException;

/**
 * Every vector under `vectors/named/`, answered by the extension's classes as the crate's own
 * runner answers it. A case's kind is told by its first directory; the shapes are written at the
 * head of `crates/lunarlight-named/tests/vectors.rs`.
 */
final class NamedVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'named';

    protected function answer(Input $input): array
    {
        $kind = strstr((string) $this->dataName(), '/', true);

        return match ($kind) {
            'edits' => ['ok' => ['edits' => Nearest::edits($input->text('one'), $input->text('other'))]],
            'within' => ['ok' => ['edits' => Nearest::within(
                $input->text('one'),
                $input->text('other'),
                $input->number('most'),
            )]],
            'budget' => ['ok' => ['edits' => self::budget($input)->allows($input->text('name'))]],
            'nearest' => ['ok' => [
                'nearest' => Nearest::to($input->text('name'), $input->texts('known'), self::budget($input)),
            ]],
            'words' => ['ok' => ['words' => Casing::words($input->text('text'))]],
            'casing' => ['ok' => self::cased($input->text('text'))],
            default => throw new RuntimeException("no kind of case {$kind}"),
        };
    }

    /**
     * The text in every casing, by the casing's name.
     *
     * @return array<string, string>
     */
    private static function cased(string $text): array
    {
        $cased = [];
        foreach (Casing::cases() as $casing) {
            $cased[$casing->value] = $casing->of($text);
        }

        return $cased;
    }

    /** The budget a case gives, or the standard one where it leaves it out. */
    private static function budget(Input $input): Budget
    {
        if (!$input->has('budget')) {
            return Budget::standard();
        }
        $budget = $input->object('budget');

        [$fewest, $letters] = [$budget->number('fewest'), $budget->number('letters_per_edit')];

        $adds = $budget->has('adds') && $budget->any('adds') === true;

        return $adds ? Budget::adding($fewest, $letters) : Budget::of($fewest, $letters);
    }
}
