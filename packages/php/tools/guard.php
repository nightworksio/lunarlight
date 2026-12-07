<?php

declare(strict_types=1);

// Says whether a package's vectors were answered by the engine a run was for, from what
// guard/Watch.php wrote during it, and fails where one was not (src/Reached.php).
//
//   php guard.php <component> <pure|native|mismatch> <record>

require __DIR__ . '/vendor/autoload.php';

use Lunarlight\Tools\Package;
use Lunarlight\Tools\Reached;
use Lunarlight\Tools\Vector;

[, $component, $mode, $record] = $argv + ['', '', '', ''];
if ($component === '' || $record === '') {
    fwrite(STDERR, "usage: php guard.php <component> <pure|native|mismatch> <record>\n");
    exit(2);
}

$vectors = array_map(strval(...), array_keys(Vector::paths($component)));
$alone = [];
foreach (Package::all() as $package) {
    if ($package->component === $component) {
        $alone = $package->alone();
    }
}
$complaints = Reached::complaints($mode, $vectors, Reached::read($record), $alone);
foreach ($complaints as $complaint) {
    fwrite(STDERR, "php {$component}: {$mode}: {$complaint}\n");
}
if ($complaints !== []) {
    exit(1);
}
echo "php {$component}: {$mode}: each of " . count($vectors) . " vectors was answered by the engine the run is for\n";
