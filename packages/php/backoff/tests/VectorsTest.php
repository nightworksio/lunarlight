<?php

declare(strict_types=1);

namespace Lunarlight\Backoff\Tests;

use Lunarlight\Backoff\Backoff;
use Lunarlight\Backoff\Draw;
use Lunarlight\Backoff\Jitter;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;
use RuntimeException;

/**
 * Every vector of `vectors/backoff/`, whose shapes are written at the head of
 * `crates/lunarlight-backoff/tests/vectors.rs`. A case's kind is told by its first directory.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'backoff';

    protected function answer(Input $input): array
    {
        return match ($this->kind()) {
            'wait' => self::waited($input),
            'jitter' => self::moved($input),
            'share' => ['ok' => ['wait_ms' => Draw::share($input->number('whole_ms'), $input->number('draw'))]],
            default => throw new RuntimeException("no kind of case {$this->kind()}"),
        };
    }

    /** @return array<string, mixed> */
    private static function waited(Input $input): array
    {
        $backoff = new Backoff(
            $input->number('first_ms'),
            $input->number('longest_ms'),
            $input->any('jitter') === true,
        );
        $draw = $input->any('draw');
        $failures = $input->number('failures');

        return ['ok' => ['wait_ms' => $backoff->wait($failures, \is_int($draw) ? $draw : null)]];
    }

    /** @return array<string, mixed> */
    private static function moved(Input $input): array
    {
        $jitter = Jitter::percent($input->number('percent'));
        $wait = $input->number('wait_ms');
        $draw = $input->number('draw');

        return $jitter === null ? ['error' => 'out_of_range'] : ['ok' => ['wait_ms' => $jitter->spread($wait, $draw)]];
    }
}
