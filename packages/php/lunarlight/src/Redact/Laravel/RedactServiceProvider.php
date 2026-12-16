<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Laravel;

use Illuminate\Contracts\Config\Repository;
use Illuminate\Support\ServiceProvider;
use Lunarlight\Redact\Redactor;

/**
 * Redacts every log channel an application has in `config/logging.php`.
 *
 * It is not discovered, so requiring the package does not change a log. Bind a
 * {@see Redactor} of your own to give it the secrets the application holds.
 */
final class RedactServiceProvider extends ServiceProvider
{
    public function register(): void
    {
        $this->app->singletonIf(Redactor::class, static fn(): Redactor => new Redactor());
    }

    public function boot(Repository $config): void
    {
        $channels = $config->get('logging.channels');
        foreach (\is_array($channels) ? $channels : [] as $name => $channel) {
            $taps = \is_array($channel) ? $channel['tap'] ?? [] : [];
            // First, because the processor that is pushed first is run last, over what the
            // others added.
            $config->set("logging.channels.{$name}.tap", [RedactsLogs::class, ...(array) $taps]);
        }
    }
}
