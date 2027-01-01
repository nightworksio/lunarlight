<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Doctor\Check;
use Lunarlight\Doctor\Evidence;
use Lunarlight\Doctor\Location;
use Lunarlight\Doctor\Report;
use Lunarlight\Doctor\Status;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;

/**
 * Every vector under `vectors/doctor/`, answered by the extension's classes as the crate's own
 * runner answers it: the report a vector writes, each secret of its evidence a `Secret`, rendered
 * the seven ways it expects.
 */
final class DoctorVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'doctor';

    protected function answer(Input $input): array
    {
        $report = new Report(
            $input->text('name'),
            array_map(self::check(...), $input->objects('checks')),
            $input->maybe('extension'),
        );
        $unplaced = $input->maybe('unplaced');

        return ['ok' => [
            'annotations' => $report->annotations($unplaced),
            'code_quality' => $report->codeQuality($unplaced),
            'github' => $report->github(),
            'json' => $report->json(),
            'markdown' => $input->has('within') ? $report->markdown($input->number('within')) : $report->markdown(),
            'sarif' => $report->sarif($unplaced, $input->maybe('root')),
            'text' => $report->text(),
        ]];
    }

    /** The check a vector writes. */
    private static function check(Input $given): Check
    {
        $check = new Check(
            $given->text('id'),
            $given->text('title'),
            Status::from($given->text('status')),
            $given->text('what'),
            $given->maybe('means'),
            $given->maybe('todo'),
            $given->maybe('said'),
        );
        if ($given->any('location') !== null) {
            $at = $given->object('location');
            $check = $check->at(new Location($at->text('file'), self::place($at, 'line'), self::place($at, 'column')));
        }
        foreach ($given->objects('evidence') as $seen) {
            $check = $check->with(new Evidence($seen->text('name'), self::value($seen)));
        }

        return $check;
    }

    /** The line or the column a vector writes, where it writes one. */
    private static function place(Input $at, string $name): ?int
    {
        return $at->any($name) === null ? null : $at->number($name);
    }

    /** The value of a piece of evidence: a text, its pieces, or null where it was never handed over. */
    private static function value(Input $seen): string|SecretText|null
    {
        if (!\is_array($seen->any('value'))) {
            return $seen->maybe('value');
        }

        return new SecretText(array_map(
            static fn(Input $piece): string|Secret => $piece->has('plain')
                ? $piece->text('plain')
                : new Secret($piece->text('secret'), $piece->maybe('name')),
            $seen->objects('value'),
        ));
    }
}
