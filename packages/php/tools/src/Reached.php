<?php

declare(strict_types=1);

namespace Lunarlight\Tools;

use UnexpectedValueException;

/**
 * Whether a package's vectors were answered by the engine a run is for.
 *
 * A package that hands its work to ext-lunarlight answers the same either way, so its
 * answers cannot say which code gave them, and one whose hand-off is broken passes every
 * vector with its own code. The guard build of the extension counts the calls of every
 * method under `Lunarlight\`, and this reads the counts around each vector:
 *
 * - `native`, with the extension: every vector reached the extension's classes of the
 *   component, and none reached the package's own engine.
 * - `pure`, without it, and `mismatch`, with one that says it is of another version: no
 *   vector reached the extension's classes.
 *
 * In every run each vector of the component is counted once, so a vector that was not run,
 * or not watched, fails as one that was answered by the wrong code does.
 *
 * A package may answer a part of its component with its own code whether the extension is
 * loaded or not, where the extension has nothing of that part to hand over. Its composer.json
 * names the directories of that part's vectors (see {@see Package::alone()}), and in a native
 * run those are held to nothing but passing once: in the other runs they still reach no
 * extension.
 */
final class Reached
{
    /** The runs, by what a vector is answered by in each. */
    public const array MODES = ['pure', 'native', 'mismatch'];

    /**
     * How many calls between two counts went to the extension's classes of `component`, and
     * how many to the package's own engine, which is what its `Internal` namespace holds.
     * Making an object of that namespace is not
     * answering with it: a scheme is described with such objects whichever engine reads it,
     * and the engine that answers calls a method of them.
     *
     * @param string $component the package's namespace below `Lunarlight\`, as `Redact`
     * @param array<string, int> $before the calls by `Class::method` before a vector
     * @param array<string, int> $after and after it
     *
     * @return array{native: int, own: int}
     */
    public static function between(string $component, array $before, array $after): array
    {
        $native = $own = 0;
        foreach ($after as $method => $calls) {
            $made = $calls - ($before[$method] ?? 0);
            if (str_starts_with($method, "Lunarlight\\Native\\{$component}\\")) {
                $native += $made;
            } elseif (
                str_starts_with($method, "Lunarlight\\{$component}\\Internal\\")
                && !str_ends_with($method, '::__construct')
            ) {
                $own += $made;
            }
        }

        return ['native' => $native, 'own' => $own];
    }

    /**
     * What is wrong with a run in `mode`, one line for each thing, and nothing where every
     * vector was answered by the code the run is for.
     *
     * @param list<string> $vectors the name of every vector of the component
     * @param list<array{vector: string, native: int, own: int}> $watched what each vector that passed reached
     * @param list<string> $alone the directories of the vectors the package answers alone
     *
     * @return list<string>
     */
    public static function complaints(string $mode, array $vectors, array $watched, array $alone = []): array
    {
        if (!\in_array($mode, self::MODES, true)) {
            return ["there is no run {$mode}"];
        }
        $complaints = $vectors === [] ? ['the component has no vectors, so nothing was shown'] : [];
        $seen = array_count_values(array_column($watched, 'vector'));
        foreach ($vectors as $vector) {
            if (($seen[$vector] ?? 0) !== 1) {
                $complaints[] = "{$vector} passed " . ($seen[$vector] ?? 0) . ' times, not once';
            }
        }
        foreach ($watched as ['vector' => $vector, 'native' => $native, 'own' => $own]) {
            if (!\in_array($vector, $vectors, true)) {
                $complaints[] = "{$vector} is no vector of the component";
            } elseif ($mode !== 'native' && $native > 0) {
                $complaints[] = "{$vector} reached the extension {$native} times, in a run without it";
            } elseif ($mode === 'native' && self::within($vector, $alone)) {
                continue;
            } elseif ($mode === 'native' && $native < 1) {
                $complaints[] = "{$vector} never reached the extension";
            } elseif ($mode === 'native' && $own > 0) {
                $complaints[] = "{$vector} reached the package's own engine {$own} times, with the extension loaded";
            }
        }

        return $complaints;
    }

    /**
     * Whether `vector` is in one of the directories `alone` names.
     *
     * @param list<string> $alone
     */
    private static function within(string $vector, array $alone): bool
    {
        foreach ($alone as $directory) {
            if (str_starts_with($vector, rtrim($directory, '/') . '/')) {
                return true;
            }
        }

        return false;
    }

    /**
     * What a file of watched vectors holds: a line of JSON for each.
     *
     * @return list<array{vector: string, native: int, own: int}>
     */
    public static function read(string $path): array
    {
        $watched = [];
        foreach (array_filter(explode("\n", Files::read($path)), static fn(string $line): bool => $line !== '') as $line) {
            $one = json_decode($line, true, 4, JSON_THROW_ON_ERROR);
            if (
                !\is_array($one) || !\is_string($one['vector'] ?? null)
                || !\is_int($one['native'] ?? null) || !\is_int($one['own'] ?? null)
            ) {
                throw new UnexpectedValueException("{$path} holds a line that is no watched vector");
            }
            $watched[] = ['vector' => $one['vector'], 'native' => $one['native'], 'own' => $one['own']];
        }

        return $watched;
    }

    /** The line `between` and a vector's name make in such a file. */
    public static function line(string $vector, int $native, int $own): string
    {
        return json_encode(['vector' => $vector, 'native' => $native, 'own' => $own], JSON_THROW_ON_ERROR) . "\n";
    }
}
