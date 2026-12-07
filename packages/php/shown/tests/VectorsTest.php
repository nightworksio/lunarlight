<?php

declare(strict_types=1);

namespace Lunarlight\Shown\Tests;

use Lunarlight\Shown\Shown;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;
use Override;

/**
 * Each vector of `vectors/shown/` is a list of texts and how each is written, as the Rust
 * crate's `tests/vectors.rs` describes them: `shown` by {@see Shown::value()}, and `shown_lines`
 * by {@see Shown::lines()}.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'shown';

    #[Override]
    protected function answer(Input $input): array
    {
        $asked = $input->has('shown') ? 'shown' : 'shown_lines';
        $shown = $asked === 'shown' ? Shown::value(...) : Shown::lines(...);
        $answers = [];
        foreach ($input->texts($asked) as $text) {
            $answers[$text] = $shown($text);
        }

        return ['ok' => $answers];
    }
}
