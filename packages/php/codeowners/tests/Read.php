<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners\Tests;

use Lunarlight\Codeowners\Codeowners;
use Lunarlight\Codeowners\Forge;
use Lunarlight\Codeowners\Owner;
use Lunarlight\Codeowners\Rule;
use Lunarlight\Codeowners\Skipped;

/** What the tests ask of a file they read, written once. */
final class Read
{
    public static function file(Forge $forge, string $text): Codeowners
    {
        return Codeowners::read($forge, $text);
    }

    /**
     * The owners of `paths` together, each once, sorted.
     *
     * @param list<string> $paths
     *
     * @return list<string>
     */
    public static function owners(Codeowners $read, array $paths): array
    {
        $written = [];
        foreach ($paths as $path) {
            foreach ($read->owners($path)->owners() as $owner) {
                $written[$owner->text()] = true;
            }
        }
        $written = array_map(strval(...), array_keys($written));
        sort($written, SORT_STRING);

        return $written;
    }

    /**
     * The GitLab sections `paths` fall in, sorted, the default one left out.
     *
     * @param list<string> $paths
     *
     * @return list<string>
     */
    public static function sections(Codeowners $read, array $paths): array
    {
        $named = [];
        foreach ($paths as $path) {
            foreach ($read->owners($path)->rules() as $rule) {
                $section = $read->sections()[$rule->section() ?? -1] ?? null;
                if ($section !== null && $section->name() !== 'codeowners') {
                    $named[$section->name()] = true;
                }
            }
        }
        $named = array_map(strval(...), array_keys($named));
        sort($named, SORT_STRING);

        return $named;
    }

    /**
     * Each skipped line's number and the kind of its reason.
     *
     * @return list<array{int, string}>
     */
    public static function skipped(Codeowners $read): array
    {
        return array_map(
            static fn(Skipped $skipped): array => [$skipped->line(), $skipped->reason()->kind()],
            $read->skipped(),
        );
    }

    /**
     * The lines of `rules`.
     *
     * @param list<Rule> $rules
     *
     * @return list<int>
     */
    public static function lines(array $rules): array
    {
        return array_map(static fn(Rule $rule): int => $rule->line(), $rules);
    }

    /**
     * Each owner's kind and text.
     *
     * @param list<Owner> $owners
     *
     * @return list<array{string, string}>
     */
    public static function written(array $owners): array
    {
        return array_map(static fn(Owner $owner): array => [$owner->kind(), $owner->text()], $owners);
    }
}
