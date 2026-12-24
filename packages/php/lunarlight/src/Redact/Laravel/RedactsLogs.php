<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Laravel;

use Illuminate\Log\Logger;
use Lunarlight\Redact\Monolog\RedactingProcessor;
use Lunarlight\Redact\Redactor;
use Monolog\Logger as Monolog;

/**
 * Redacts one log channel, as an entry of its `tap` in `config/logging.php`. A logger that
 * redacts already, as one a channel was tapped twice for, is left as it is.
 */
final readonly class RedactsLogs
{
    public function __construct(private Redactor $redactor)
    {
    }

    public function __invoke(Logger $logger): void
    {
        $monolog = $logger->getLogger();
        if (!$monolog instanceof Monolog) {
            return;
        }
        foreach ($monolog->getProcessors() as $processor) {
            if ($processor instanceof RedactingProcessor) {
                return;
            }
        }
        $monolog->pushProcessor(new RedactingProcessor($this->redactor));
    }
}
