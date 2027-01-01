<?php

declare(strict_types=1);

use Lunarlight\Redact\Redactor;
use Lunarlight\Redact\Report;
use Lunarlight\Redact\Rules;

/*
 * Whether the extension loads in this PHP and answers, for oldest.sh, which runs it in a PHP that has
 * nothing but the extension: neither PHPUnit nor Composer.
 */
if (!extension_loaded('lunarlight')) {
    echo "php: the extension does not load\n";
    exit(1);
}
$rules = new Rules(marker: '<gone>', known: ['DOOR' => 'opensesame']);
$said = new Redactor($rules)->text('say opensesame', new Report());
if ($said !== 'say <gone>') {
    echo "php: the extension loads, and answers otherwise\n";
    exit(1);
}
