<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Codeowners\Codeowners;
use Lunarlight\Codeowners\CodeownersError;
use Lunarlight\Codeowners\Forge;
use Lunarlight\Codeowners\Limits;
use Lunarlight\Codeowners\Owner;
use Lunarlight\Codeowners\Rule;
use Lunarlight\Codeowners\Section;
use Lunarlight\Codeowners\Skipped;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\Vector;
use Lunarlight\Tests\Support\VectorsTestCase;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;

/**
 * Every vector under `vectors/codeowners/`, answered by the extension's classes as the crate's own
 * runner answers it. What each kind of case holds is in `vectors/codeowners/README.md`. Every file
 * is also written again and read back, which gives the same rules, sections and owners.
 */
final class CodeownersVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'codeowners';

    /** The kind of the vector being answered: the first directory of its case. */
    private string $kind = '';

    #[Override]
    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(string $path): void
    {
        $this->kind = Vector::kindOf(self::COMPONENT, $path);
        parent::testTheVectorIsAnswered($path);
    }

    protected function answer(Input $input): array
    {
        $forge = Forge::from($input->text('forge'));
        $paths = $input->texts('paths');
        try {
            $read = new Codeowners($forge, $input->text('file'), self::limits($input->object('limits')));
        } catch (CodeownersError $refused) {
            return ['error' => $refused->kind()];
        }
        self::assertSame($forge, $read->forge);
        self::assertWrittenIsReadAlike($read, $paths);
        $skipped = array_map(
            static fn(Skipped $skipped): array => ['line' => $skipped->line, 'reason' => $skipped->reason->value],
            $read->skipped(),
        );

        return ['ok' => match ($this->kind) {
            'owners' => [
                'skipped' => $skipped,
                'paths' => array_map(static fn(string $path): array => self::owned($read, $path), $paths),
            ],
            'write' => ['written' => $read->write()],
            default => [
                'rules' => array_map(self::rule(...), $read->rules()),
                'sections' => array_map(self::section(...), $read->sections()),
                'skipped' => $skipped,
            ],
        }];
    }

    /** The limits a vector sets, each the reader's own where it is left out. */
    private static function limits(Input $given): Limits
    {
        $limits = new Limits();
        $set = [
            'bytes' => static fn(Limits $limits, int $most): Limits => $limits->bytes($most),
            'lines' => static fn(Limits $limits, int $most): Limits => $limits->lines($most),
            'line_bytes' => static fn(Limits $limits, int $most): Limits => $limits->lineBytes($most),
            'pattern_bytes' => static fn(Limits $limits, int $most): Limits => $limits->patternBytes($most),
            'owners' => static fn(Limits $limits, int $most): Limits => $limits->owners($most),
            'path_bytes' => static fn(Limits $limits, int $most): Limits => $limits->pathBytes($most),
            'compiled_line' => static fn(Limits $limits, int $most): Limits => $limits->compiledLine($most),
            'compiled' => static fn(Limits $limits, int $most): Limits => $limits->compiled($most),
        ];
        foreach ($set as $name => $setting) {
            $limits = $given->has($name) ? $setting($limits, $given->number($name)) : $limits;
        }

        return $limits;
    }

    /** @return array<string, mixed> */
    private static function rule(Rule $rule): array
    {
        return [
            'line' => $rule->line,
            'pattern' => $rule->pattern,
            'negated' => $rule->negated,
            'owners' => array_map(
                static fn(Owner $owner): array => ['kind' => $owner->kind->value, 'owner' => $owner->written],
                $rule->owners(),
            ),
            'section' => $rule->section,
            'optional' => $rule->optional,
            'approvals' => $rule->approvals,
        ];
    }

    /** @return array{name: string, optional: bool} */
    private static function section(Section $section): array
    {
        return ['name' => $section->name, 'optional' => $section->optional];
    }

    /** @return array<string, mixed> */
    private static function owned(Codeowners $read, string $path): array
    {
        try {
            $ownership = $read->owners($path);
        } catch (CodeownersError $refused) {
            return ['path' => $path, 'error' => $refused->kind()];
        }

        return [
            'path' => $path,
            'lines' => array_map(static fn(Rule $rule): int => $rule->line, $ownership->rules()),
            'owners' => array_map(strval(...), $ownership->owners()),
        ];
    }

    /**
     * That what `read` writes, read again, gives the same rules but for their lines, the same
     * sections and the same owners of each of `paths`, and skips no line.
     *
     * @param list<string> $paths
     */
    private static function assertWrittenIsReadAlike(Codeowners $read, array $paths): void
    {
        $again = new Codeowners($read->forge, $read->write(), new Limits()->lineBytes(1 << 20)->bytes(1 << 24));
        self::assertSame(self::kept($read), self::kept($again));
        self::assertSame([], $again->skipped());
        foreach ($paths as $path) {
            $owned = self::owned($read, $path);
            if (\array_key_exists('owners', $owned)) {
                self::assertSame($owned['owners'], self::owned($again, $path)['owners'] ?? null, $path);
            }
        }
    }

    /**
     * The rules and the sections of `file`, each rule without its line.
     *
     * @return array{list<array<string, mixed>>, list<array{name: string, optional: bool}>}
     */
    private static function kept(Codeowners $file): array
    {
        return [
            array_map(static fn(Rule $rule): array => [...self::rule($rule), 'line' => 0], $file->rules()),
            array_map(self::section(...), $file->sections()),
        ];
    }
}
