<?php

declare(strict_types=1);

namespace Lunarlight\Doctor\Tests;

use Lunarlight\Doctor\Evidence;
use Lunarlight\Doctor\Finding;
use Lunarlight\Doctor\Location;
use Lunarlight\Doctor\Report;
use Lunarlight\Doctor\Shown;
use Lunarlight\Doctor\Status;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\Vector;
use Lunarlight\Tools\VectorsTestCase;
use Override;

/**
 * Each vector of `vectors/doctor/` is one report and the exact output of all six renderers for
 * it, as the Rust crate's `tests/vectors.rs` describes them. Each of `vectors/shown/` is texts and
 * how {@see Shown} writes each: the rule the text report writes by is a component of its own,
 * which this package exports.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'doctor';

    /** @return array<string, array{string}> */
    #[Override]
    public static function vectors(): array
    {
        $shown = [];
        foreach (Vector::paths('shown') as $case => $path) {
            $shown["shown/{$case}"] = $path;
        }

        return parent::vectors() + $shown;
    }

    protected function answer(Input $input): array
    {
        foreach (['shown' => Shown::value(...), 'shown_lines' => Shown::lines(...)] as $asked => $shown) {
            if ($input->has($asked)) {
                $answers = [];
                foreach ($input->texts($asked) as $text) {
                    $answers[$text] = $shown($text);
                }

                return ['ok' => $answers];
            }
        }
        $report = new Report($input->text('name'));
        foreach ($input->objects('checks') as $checked) {
            $report->push($checked->text('id'), $checked->text('title'), self::finding($checked));
        }

        $within = $input->has('within') ? $input->number('within') : Report::STEP_SUMMARY;
        $unplaced = $input->maybe('unplaced');

        return ['ok' => [
            'text' => $report->text(),
            'json' => $report->json(),
            'github' => $report->github(),
            'markdown' => $report->markdown($within),
            'sarif' => $report->sarif($unplaced, $input->maybe('root')),
            'code_quality' => $report->codeQuality($unplaced),
        ]];
    }

    private static function finding(Input $checked): Finding
    {
        $what = $checked->text('what');
        $means = $checked->maybe('means');
        $todo = $checked->maybe('todo');
        $finding = match (Status::from($checked->text('status'))) {
            Status::Ok => Finding::ok($what),
            Status::Skip => Finding::skip($what),
            Status::Warn => Finding::warn($what, (string) $means, (string) $todo),
            Status::Fail => Finding::fail($what, (string) $means, (string) $todo),
        };
        $finding = $means === null ? $finding : $finding->withMeans($means);
        $finding = $todo === null ? $finding : $finding->withTodo($todo);
        if ($checked->any('location') !== null) {
            $place = $checked->object('location');
            $line = $place->any('line');
            $column = $place->any('column');
            $finding = $finding->at(Location::atColumn(
                $place->text('file'),
                \is_int($line) ? $line : 0,
                \is_int($column) ? $column : 0,
            ));
        }
        foreach ($checked->objects('evidence') as $seen) {
            $finding = $finding->with(self::evidence($seen));
        }

        return $finding;
    }

    private static function evidence(Input $seen): Evidence
    {
        $name = $seen->text('name');
        if ($seen->any('value') === null) {
            return Evidence::withheld($name);
        }
        $value = SecretText::empty();
        foreach ($seen->objects('value') as $piece) {
            $secret = $piece->maybe('secret');
            $named = $piece->maybe('name');
            $value = match (true) {
                $secret === null => $value->then($piece->text('plain')),
                $named === null => $value->thenSecret(Secret::of($secret)),
                default => $value->thenSecret(Secret::named($named, $secret)),
            };
        }

        return Evidence::shown($name, $value);
    }
}
