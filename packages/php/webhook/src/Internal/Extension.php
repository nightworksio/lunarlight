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

    /** Whether the extension is asked at all, which it is not while {@see self::without()} runs. */
    private static bool $asked = true;

    public static function answers(string $extension = 'lunarlight'): bool
    {
        $version = strtoupper($extension) . '_WEBHOOK_VERSION';

        return self::$asked
            && \extension_loaded($extension) && \defined($version) && \constant($version) === self::VERSION;
    }

    /**
     * What `made` gives, made while no extension is asked: an object made in it is the
     * package's own and answers with the package's own code wherever it is used afterwards.
     * A test of that code makes its objects here, so that it tests the same thing whether or
     * not the extension is loaded.
     *
     * @template T
     *
     * @param callable(): T $made
     *
     * @return T
     */
    public static function without(callable $made): mixed
    {
        $asked = self::$asked;
        self::$asked = false;
        try {
            return $made();
        } finally {
            self::$asked = $asked;
        }
    }
}
