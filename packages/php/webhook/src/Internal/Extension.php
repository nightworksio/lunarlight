<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Internal;

/**
 * Whether the extension can answer for this package.
 *
 * The extension is this engine compiled, and is only faster. One of another version may
 * answer differently, so it is asked for the version of this component and not for its own.
 * Every package has this file, the same but for the name of its component.
 *
 * @internal
 */
final class Extension
{
    /** The version of this package, which the extension has to have built in. */
    public const string VERSION = '0.0.0';

    public static function answers(string $extension = 'lunarlight'): bool
    {
        $version = strtoupper($extension) . '_WEBHOOK_VERSION';

        return \extension_loaded($extension) && \defined($version) && \constant($version) === self::VERSION;
    }
}
