<?php

declare(strict_types=1);

namespace Lunarlight\Units\Tests;

use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;
use Lunarlight\Units\Bare;
use Lunarlight\Units\Places;
use Lunarlight\Units\Size;
use Lunarlight\Units\System;
use Lunarlight\Units\UnitsError;
use Override;
use RuntimeException;

/**
 * Every vector of `vectors/units/`, whose shapes are written at the head of
 * `crates/lunarlight-units/tests/vectors.rs`. A case's kind is told by its first directory, and a
 * count of bytes is a decimal text.
 *
 * Lengths of time and rates are passed over: PHP reaches them through the extension alone, and
 * this package, which the extension replaces, does not answer them.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'units';

    /** The cases passed over, by the start of their paths. */
    protected const array PASSED_OVER = ['duration/', 'rate/'];

    #[Override]
    protected function answer(Input $input): array
    {
        return match ($this->kind()) {
            'write' => self::written($input),
            'read' => self::read($input),
            default => throw new RuntimeException("no kind of case {$this->kind()}"),
        };
    }

    /** @return array<string, mixed> */
    private static function written(Input $input): array
    {
        $places = $input->has('places') ? Places::of($input->number('places')) : Places::one();
        $bytes = $input->text('bytes');
        if ((string) (int) $bytes !== $bytes) {
            throw new RuntimeException("{$bytes} is no count of bytes PHP holds");
        }

        return ['ok' => ['written' => Size::write((int) $bytes, System::from($input->text('system')), $places)]];
    }

    /** @return array<string, mixed> */
    private static function read(Input $input): array
    {
        $bare = Bare::from($input->maybe('bare') ?? Bare::Refused->value);
        try {
            return ['ok' => ['bytes' => (string) Size::read($input->text('text'), $bare)]];
        } catch (UnitsError $error) {
            return $error->meant === null
                ? ['error' => $error->kind()]
                : ['error' => $error->kind(), 'meant' => $error->meant];
        }
    }
}
