<?php

declare(strict_types=1);

// The tests of the extension run on the tools every package shares, with the
// classes of the packages beside them: the extension throws their exceptions.

require __DIR__ . '/../../../packages/php/tools/bootstrap.php';

$loader = require __DIR__ . '/../../../packages/php/tools/vendor/autoload.php';
assert($loader instanceof Composer\Autoload\ClassLoader);
$loader->addPsr4('Lunarlight\\Native\\Tests\\', __DIR__);
