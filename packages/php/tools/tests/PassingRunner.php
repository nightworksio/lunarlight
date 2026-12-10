<?php

declare(strict_types=1);

namespace Lunarlight\Tools\Tests;

use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;

/** A package's runner that passes over a kind of case, as a package the extension replaces does. */
final class PassingRunner extends VectorsTestCase
{
    protected const string COMPONENT = 'redact';

    protected const array PASSED_OVER = ['keys/'];

    protected function answer(Input $input): array
    {
        return ['ok' => $input->text('text')];
    }
}
