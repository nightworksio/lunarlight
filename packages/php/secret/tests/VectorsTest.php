<?php

declare(strict_types=1);

namespace Lunarlight\Secret\Tests;

use Lunarlight\Secret\Withholder;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;
use RuntimeException;

/**
 * Every vector of `vectors/secret/`, whose shapes are written at the head of
 * `crates/lunarlight-secret/tests/vectors.rs`. A case's kind is told by its first directory.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'secret';

    protected function answer(Input $input): array
    {
        return match ($this->kind()) {
            'setting' => ['ok' => ['secret' => Withholder::isSecret($input->text('name'))]],
            default => throw new RuntimeException("no kind of case {$this->kind()}"),
        };
    }

    /** The first directory of the case this test runs, which says what kind of case it is. */
    private function kind(): string
    {
        $path = $this->providedData()[0] ?? null;

        return \is_string($path) ? basename(\dirname($path)) : '';
    }
}
