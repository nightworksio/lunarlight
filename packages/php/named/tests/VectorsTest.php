<?php

declare(strict_types=1);

namespace Lunarlight\Named\Tests;

use Lunarlight\Named\Budget;
use Lunarlight\Named\Nearest;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;
use Override;
use RuntimeException;

/**
 * Every vector of `vectors/named/`, whose shapes are written at the head of
 * `crates/lunarlight-named/tests/vectors.rs`. A case's kind is told by its first directory.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'named';

    #[Override]
    protected function answer(Input $input): array
    {
        return match ($this->kind()) {
            'edits' => ['ok' => ['edits' => Nearest::edits($input->text('one'), $input->text('other'))]],
            'budget' => ['ok' => ['edits' => self::budget($input)->allows($input->text('name'))]],
            'nearest' => ['ok' => [
                'nearest' => Nearest::to($input->text('name'), $input->texts('known'), self::budget($input)),
            ]],
            default => throw new RuntimeException("no kind of case {$this->kind()}"),
        };
    }

    /** The budget a case gives, or the standard one where it leaves it out. */
    private static function budget(Input $input): Budget
    {
        if (!$input->has('budget')) {
            return Budget::standard();
        }
        $budget = $input->object('budget');

        return Budget::of($budget->number('fewest'), $budget->number('letters_per_edit'));
    }
}
