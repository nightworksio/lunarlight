<?php

declare(strict_types=1);

namespace Lunarlight\Tools\Tests;

use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;

/** A package's runner that names a kind of case to pass over that the component has none of. */
final class AmissRunner extends VectorsTestCase
{
    protected const string COMPONENT = 'redact';

    protected const array PASSED_OVER = ['no-such-kind/'];

    protected function answer(Input $input): array
    {
        return ['ok' => $input->text('text')];
    }
}
