<?php

declare(strict_types=1);

namespace Lunarlight\Tools\Tests;

use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;

/** A package's runner that answers with the text it is given, and knows nothing else. */
final class Runner extends VectorsTestCase
{
    protected const string COMPONENT = 'redact';

    protected function answer(Input $input): array
    {
        return ['ok' => $input->text('text')];
    }
}
