<?php

// The fixture's vector runner, written from Lunarlight's vectors/README.md
// alone, as a project that holds its own code to its vectors writes one:
//
//     php vectors.php <vectors directory> <component> [<part>...]
//
// It answers every case below the component's directory, or below each
// part's, with `Sum::of`, and writes a line of JSON for each. Its exit
// status is 0 when every case passed, 1 when one failed or there was none,
// and 2 when it could not run.

declare(strict_types=1);

require __DIR__ . '/vendor/autoload.php';

use KitFixture\Sum;

/**
 * Every `.json` file below `$directory`, read from it as it is, passing over
 * each file and directory whose name begins with `.`.
 *
 * @param list<string> $found
 */
function collect(string $directory, array &$found): void
{
    $names = is_dir($directory) ? scandir($directory) : false;
    if ($names === false) {
        throw new RuntimeException("{$directory} cannot be read");
    }
    foreach ($names as $name) {
        if (str_starts_with($name, '.')) {
            continue;
        }
        $path = "{$directory}/{$name}";
        if (is_dir($path)) {
            collect($path, $found);
        } elseif (str_ends_with($name, '.json')) {
            $found[] = $path;
        }
    }
}

/** Whether `$value` is a JSON object, as an array decodes it. */
function isObject(mixed $value): bool
{
    return is_array($value) && ($value === [] || !array_is_list($value));
}

/** `$value` with the keys of every object sorted, so two compare alike. */
function canonical(mixed $value): mixed
{
    if (!is_array($value)) {
        return $value;
    }
    $value = array_map(canonical(...), $value);
    if (!array_is_list($value)) {
        ksort($value);
    }
    return $value;
}

/** The keys of an object, sorted and joined, to compare with those it must have. */
function keys(array $object): string
{
    $keys = array_map(strval(...), array_keys($object));
    sort($keys);
    return implode(', ', $keys);
}

/**
 * Why the case at `$path` failed: not in the format, not of the one kind
 * `Sum::of` answers, or not answered as its `expect` says; null where it
 * passed.
 */
function answer(string $component, string $name, string $path): ?string
{
    try {
        $vector = json_decode((string) file_get_contents($path), true, 512, JSON_THROW_ON_ERROR);
    } catch (JsonException $error) {
        return "not JSON: {$error->getMessage()}";
    }
    if (!isObject($vector)) {
        return 'a vector is an object';
    }
    if (keys($vector) !== 'case, component, expect, input') {
        return 'its keys are ' . keys($vector) . ', not component, case, input and expect';
    }
    if ($vector['component'] !== $component || $vector['case'] !== $name) {
        return 'its component or its case is not its path';
    }
    if (!str_starts_with($name, 'sum/')) {
        return 'Sum::of answers the kind sum alone';
    }
    $input = $vector['input'];
    if (!isObject($input) || keys($input) !== 'a, b') {
        return 'the input of a sum is an object of a and b';
    }
    if (!is_int($input['a']) || !is_int($input['b'])) {
        return 'a and b are integers';
    }
    try {
        $answered = ['ok' => ['sum' => Sum::of($input['a'], $input['b'])]];
    } catch (Throwable $error) {
        return "Sum::of threw: {$error->getMessage()}";
    }
    if (canonical($answered) === canonical($vector['expect'])) {
        return null;
    }
    return 'expected ' . json_encode($vector['expect']) . ', answered ' . json_encode($answered);
}

/**
 * The run, as its exit status.
 *
 * @param list<string> $arguments
 */
function main(array $arguments): int
{
    [$directory, $component] = [$arguments[0] ?? null, $arguments[1] ?? null];
    if ($directory === null || $component === null) {
        fwrite(STDERR, "usage: php vectors.php <vectors directory> <component> [<part>...]\n");
        return 2;
    }
    $root = "{$directory}/{$component}";
    $parts = array_slice($arguments, 2);
    $cases = [];
    try {
        foreach ($parts === [] ? [$root] : array_map(fn (string $part): string => "{$root}/{$part}", $parts) as $start) {
            collect($start, $cases);
        }
    } catch (RuntimeException $error) {
        fwrite(STDERR, "vectors: {$error->getMessage()}\n");
        return 2;
    }
    sort($cases);
    $passed = $cases !== [];
    foreach ($cases as $path) {
        $name = substr($path, strlen($root) + 1, -strlen('.json'));
        $detail = answer($component, $name, $path);
        $passed = $passed && $detail === null;
        $line = ['component' => $component, 'case' => $name, 'outcome' => $detail === null ? 'pass' : 'fail'];
        if ($detail !== null) {
            $line['detail'] = $detail;
        }
        echo json_encode($line, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES), "\n";
    }
    return $passed ? 0 : 1;
}

exit(main(array_slice($argv, 1)));
