<?php

declare(strict_types=1);

// The tests of the extension run on tools of their own, installed beside them from
// `composer.json`, and load no package: every class they test is one the extension registers.

$loader = require __DIR__ . '/vendor/autoload.php';
assert($loader instanceof Composer\Autoload\ClassLoader);
$loader->addPsr4('Lunarlight\\Native\\Tests\\', __DIR__);
$loader->addPsr4('Lunarlight\\Tests\\Support\\', __DIR__ . '/Support');
