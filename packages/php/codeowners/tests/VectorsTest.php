<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners\Tests;

use Lunarlight\Codeowners\Codeowners;
use Lunarlight\Codeowners\CodeownersError;
use Lunarlight\Codeowners\Forge;
use Lunarlight\Codeowners\Limits;
use Lunarlight\Codeowners\Owner;
use Lunarlight\Codeowners\Rule;
use Lunarlight\Codeowners\Section;
use Lunarlight\Codeowners\Skipped;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;
use RuntimeException;

/**
 * Every vector of `vectors/codeowners/`, whose shapes are written in its README. A case's kind
 * is told by its first directory, and the forge by the one below it.
 *
 * The cases of `compiled/` set limits that are counted in the Rust engine's measure, which this
 * package does not count in; they are answered here alike all the same, as each sets a limit far
 * from what its expressions take in either measure.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'codeowners';

    protected function answer(Input $input): array
    {
        $forge = Forge::named($input->text('forge')) ?? throw new RuntimeException('the vector names no forge');
        try {
            $read = Codeowners::with($forge, $input->text('file'), self::limits($input->object('limits')));
        } catch (CodeownersError $error) {
            // What a refused file leaves unread was known, as Rust reads it all.
            $input->any('paths');

            return ['error' => $error->kind()];
        }
        $skipped = array_map(
            static fn(Skipped $skipped): array => ['line' => $skipped->line(), 'reason' => $skipped->reason()->kind()],
            $read->skipped(),
        );

        return ['ok' => match ($this->kind()) {
            'read', 'compiled' => [
                'rules' => array_map(static fn(Rule $rule): array => [
                    'line' => $rule->line(),
                    'pattern' => $rule->pattern(),
                    'negated' => $rule->negated(),
                    'owners' => array_map(
                        static fn(Owner $owner): array => ['kind' => $owner->kind(), 'owner' => $owner->text()],
                        $rule->owners(),
                    ),
                    'section' => $rule->section() === null ? null : $read->sections()[$rule->section()]->name(),
                    'optional' => $rule->optional(),
                    'approvals' => $rule->approvals(),
                ], $read->rules()),
                'sections' => array_map(
                    static fn(Section $section): array => [
                        'name' => $section->name(),
                        'optional' => $section->optional(),
                    ],
                    $read->sections(),
                ),
                'skipped' => $skipped,
            ],
            'owners' => ['skipped' => $skipped, 'paths' => array_map(static function (string $path) use ($read): array {
                try {
                    $ownership = $read->owners($path);
                } catch (CodeownersError $error) {
                    return ['path' => $path, 'error' => $error->kind()];
                }

                return [
                    'path' => $path,
                    'lines' => array_map(static fn(Rule $rule): int => $rule->line(), $ownership->rules()),
                    'owners' => array_map(static fn(Owner $owner): string => $owner->text(), $ownership->owners()),
                ];
            }, $input->texts('paths'))],
            default => throw new RuntimeException("no kind of case {$this->kind()}"),
        }];
    }

    /** The first directory of the case this test runs, which says what kind of case it is. */
    private function kind(): string
    {
        $path = $this->providedData()[0] ?? null;

        return \is_string($path) ? basename(\dirname($path, 2)) : '';
    }

    /** The limits a vector sets, each the default where it is left out. */
    private static function limits(Input $bounds): Limits
    {
        $bound = static fn(string $name, int $otherwise): int
            => $bounds->has($name) ? $bounds->number($name) : $otherwise;

        return new Limits(
            $bound('bytes', Limits::BYTES),
            $bound('lines', Limits::LINES),
            $bound('line_bytes', Limits::LINE_BYTES),
            $bound('owners', Limits::OWNERS),
            $bound('path_bytes', Limits::PATH_BYTES),
            $bound('compiled_line', Limits::COMPILED_LINE),
            $bound('compiled', Limits::COMPILED),
        );
    }
}
