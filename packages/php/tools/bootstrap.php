<?php

declare(strict_types=1);

// Every package says in its own composer.json where its classes are, so a
// package is found here without being listed here.

$loader = require __DIR__ . '/vendor/autoload.php';
assert($loader instanceof Composer\Autoload\ClassLoader);

// What PHPUnit calls during a guard run (run.sh), which is no part of the tools' own code.
$loader->addPsr4('Lunarlight\\Tools\\Guard\\', __DIR__ . '/guard');

foreach (Lunarlight\Tools\Package::all() as $package) {
    foreach ($package->namespaces() as $namespace => $directory) {
        $loader->addPsr4($namespace, $directory);
    }
}

// PHPUnit compares an object by what a cast to an array shows, which is nothing of a
// SensitiveParameterValue: every package's tests compare what one holds instead.
SebastianBergmann\Comparator\Factory::getInstance()->register(new Lunarlight\Tools\HeldComparator());
