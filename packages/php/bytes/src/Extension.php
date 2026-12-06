<?php

declare(strict_types=1);

namespace Lunarlight\Bytes;

/**
 * Whether ext-lunarlight answers for a component of this version.
 *
 * The extension is the engine compiled, and is only faster. One of another version may
 * answer differently, so it is asked for the version it built each component at, and a
 * package hands its work over only where that is this one. Every Lunarlight package is
 * released at one version and requires this package at it, so the version here is the
 * version of the package that asks.
 *
 * @internal
 */
final class Extension
{
    /** The version of the packages, which the extension has to have built the component at. */
    public const string VERSION = '0.0.0';

    /** Whether the extension is asked at all, which it is not while {@see self::without()} runs. */
    private static bool $asked = true;

    /** Whether `extension` is loaded and built `component`, as `redact`, at this version. */
    public static function answers(string $component, string $extension = 'lunarlight'): bool
    {
        $version = strtoupper("{$extension}_{$component}_VERSION");

        return self::$asked
            && \extension_loaded($extension) && \defined($version) && \constant($version) === self::VERSION;
    }

    /**
     * What `made` gives, made while no extension is asked: an object made in it is a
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
