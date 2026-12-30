<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;
use Lunarlight\Units\Bare;
use Lunarlight\Units\Duration;
use Lunarlight\Units\Places;
use Lunarlight\Units\Rate;
use Lunarlight\Units\Size;
use Lunarlight\Units\System;
use Lunarlight\Units\TimeError;
use Lunarlight\Units\TimeUnit;
use Lunarlight\Units\UnitsError;
use RuntimeException;
use ValueError;

/**
 * Every vector under `vectors/units/`, answered by the extension's classes as the crate's own runner
 * answers it. A case's kind is told by its directories; the shapes are written at the head of
 * `crates/lunarlight-units/tests/vectors.rs`.
 */
final class UnitsVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'units';

    protected function answer(Input $input): array
    {
        $path = (string) $this->dataName();

        try {
            return match (true) {
                str_starts_with($path, 'write/') => self::written($input),
                str_starts_with($path, 'read/') => self::read($input),
                str_starts_with($path, 'duration/read/') => [
                    'ok' => ['milliseconds' => Duration::read($input->text('text'))],
                ],
                str_starts_with($path, 'duration/write/') => ['ok' => self::writtenLength($input)],
                str_starts_with($path, 'duration/decimal/') => [
                    'ok' => Duration::decimal($input->text('text'), TimeUnit::from($input->text('unit'))),
                ],
                str_starts_with($path, 'rate/read/') => self::rate(Rate::read($input->text('text'))),
                str_starts_with($path, 'rate/exceeds/') => [
                    'ok' => Rate::read($input->text('rate'))->exceeds(Rate::read($input->text('other'))),
                ],
                default => throw new RuntimeException("no kind of case {$path}"),
            };
        } catch (UnitsError $refused) {
            return self::refused($refused->kind(), $refused->meant?->value);
        } catch (TimeError $refused) {
            return self::refused($refused->kind(), $refused->meant?->value);
        }
    }

    /** @return array<string, mixed> */
    private static function written(Input $input): array
    {
        $places = $input->has('places') ? Places::of($input->number('places')) : Places::one();
        $bytes = $input->text('bytes');
        if ((string) (int) $bytes !== $bytes) {
            throw new RuntimeException("{$bytes} is no count of bytes PHP holds");
        }
        $system = System::from($input->text('system'));

        return ['ok' => ['written' => Size::write((int) $bytes, $system, $places)]];
    }

    /**
     * The length written, or null where it is past the most, which no language writes.
     *
     * @return array<string, string>|null
     */
    private static function writtenLength(Input $input): ?array
    {
        try {
            return ['written' => Duration::write($input->number('milliseconds'))];
        } catch (ValueError) {
            return null;
        }
    }

    /** @return array<string, mixed> */
    private static function read(Input $input): array
    {
        $bare = Bare::from($input->maybe('bare') ?? Bare::Refused->value);

        return ['ok' => ['bytes' => (string) Size::read($input->text('text'), $bare)]];
    }

    /** @return array<string, mixed> */
    private static function rate(Rate $rate): array
    {
        return ['ok' => ['count' => $rate->count, 'per' => $rate->per->value, 'written' => (string) $rate]];
    }

    /**
     * A refusal of its kind, and the symbol a slip of a unit meant where it names one.
     *
     * @return array<string, string>
     */
    private static function refused(string $kind, ?string $meant): array
    {
        return $meant === null ? ['error' => $kind] : ['error' => $kind, 'meant' => $meant];
    }
}
