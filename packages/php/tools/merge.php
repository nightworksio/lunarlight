<?php

declare(strict_types=1);

// Merges the coverage of a package's runs of its suite, without the extension and with it,
// into the one report every line is held to (clover.xml) and the one Infection reads
// (coverage-xml/), both in the directory named first. A line either run ran is run: the
// package answers through the one or the other, and its suite is the same in both.
//
//   php merge.php <build> <coverage.php>...

require __DIR__ . '/vendor/autoload.php';

use PHPUnit\Runner\Version;
use SebastianBergmann\CodeCoverage\Report\Facade;
use SebastianBergmann\CodeCoverage\Serialization\Merger;

$build = $argv[1] ?? '';
$runs = array_values(array_filter(\array_slice($argv, 2), static fn(string $run): bool => $run !== ''));
if ($build === '' || $runs === []) {
    fwrite(STDERR, "usage: php merge.php <build> <coverage.php>...\n");
    exit(2);
}

$merged = (new Merger())->merge($runs);
$report = Facade::fromSerializedData($merged);
$report->renderClover("{$build}/clover.xml");
$report->renderXml("{$build}/coverage/coverage-xml", true, null, null, Version::id());
