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
 *
 * A channel is tapped once, however often the application boots over a cached configuration
 * that holds the tap already. A `stack` channel is not tapped: it runs what its channels'
 * taps added. What is no channel, as a name that holds no array, is left as it is.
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
        if (!\is_array($channels)) {
            return;
        }
        foreach ($channels as $name => $channel) {
            if (!\is_array($channel) || ($channel['driver'] ?? null) === 'stack') {
                continue;
            }
            $taps = (array) ($channel['tap'] ?? []);
            if (\in_array(RedactsLogs::class, $taps, true)) {
                continue;
            }
            // First, because the processor that is pushed first is run last, over what the
            // others added.
            $channel['tap'] = [RedactsLogs::class, ...$taps];
            $channels[$name] = $channel;
        }
        // The channels are set as a whole, as a name may hold a dot, which a key of `set` reads
        // as a step down.
        $config->set('logging.channels', $channels);
    }
}
