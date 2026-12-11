<?php

declare(strict_types=1);

// Says whether a package's vectors were answered by the engine a run was for, from what
// guard/Watch.php wrote during it, and fails where one was not (src/Reached.php). The
// vectors are those the package's runner answers, through any of its providers (its
// `allAnswered`): a case it passes over (its PASSED_OVER) is run in no mode, so none is asked
// of it.
//
//   php guard.php <component> <pure|native|mismatch> <record> <runner>
//
// <runner> is the package's VectorsTest.php.

require __DIR__ . '/vendor/autoload.php';

use Lunarlight\Tools\Reached;
use Lunarlight\Tools\VectorsTestCase;

[, $component, $mode, $record, $runner] = $argv + ['', '', '', '', ''];
if ($component === '' || $record === '' || $runner === '') {
    fwrite(STDERR, "usage: php guard.php <component> <pure|native|mismatch> <record> <runner>\n");
    exit(2);
}

$declared = get_declared_classes();
require_once $runner;
$runners = array_values(array_filter(
    array_diff(get_declared_classes(), $declared),
    static fn(string $class): bool => is_subclass_of($class, VectorsTestCase::class),
));
if (count($runners) !== 1) {
    fwrite(STDERR, "php {$component}: {$runner} declares no single runner of vectors\n");
    exit(2);
}
$vectors = $runners[0]::allAnswered();
$complaints = Reached::complaints($mode, $vectors, Reached::read($record));
foreach ($complaints as $complaint) {
    fwrite(STDERR, "php {$component}: {$mode}: {$complaint}\n");
}
if ($complaints !== []) {
    exit(1);
}
echo "php {$component}: {$mode}: each of " . count($vectors) . " vectors was answered by the engine the run is for\n";
