<?php

declare(strict_types=1);

use Lunarlight\Redact\Monolog\RedactingProcessor;
use Monolog\Handler\StreamHandler;
use Monolog\Logger;

require __DIR__ . '/../vendor/autoload.php';

$logger = new Logger('app', [new StreamHandler('php://output')], [new RedactingProcessor()]);

$logger->error('password=hunter2', ['token' => 'abc', 'user' => 7]);
