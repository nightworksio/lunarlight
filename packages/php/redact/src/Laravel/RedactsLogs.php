<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Laravel;

use Illuminate\Log\Logger;
use Lunarlight\Redact\Monolog\RedactingProcessor;
use Lunarlight\Redact\Redactor;
use Monolog\Logger as Monolog;

/** Redacts one log channel, as an entry of its `tap` in `config/logging.php`. */
final readonly class RedactsLogs
{
    public function __construct(private Redactor $redactor) {}

    public function __invoke(Logger $logger): void
    {
        $monolog = $logger->getLogger();
        if ($monolog instanceof Monolog) {
            $monolog->pushProcessor(new RedactingProcessor($this->redactor));
        }
    }
}
