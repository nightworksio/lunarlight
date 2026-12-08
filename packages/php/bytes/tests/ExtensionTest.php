<?php

declare(strict_types=1);

namespace Lunarlight\Bytes\Tests;

use Lunarlight\Bytes\Extension;
use PHPUnit\Framework\TestCase;
use RuntimeException;

final class ExtensionTest extends TestCase
{
    public function testOnlyALoadedExtensionOfThisVersionAnswers(): void
    {
        self::assertFalse(Extension::answers('redact', 'json'), 'it has no such component');
        \define('JSON_REDACT_VERSION', Extension::VERSION);
        \define('PCRE_REDACT_VERSION', Extension::VERSION . '1');
        \define('NOBODY_REDACT_VERSION', Extension::VERSION);

        self::assertTrue(Extension::answers('redact', 'json'));
        self::assertFalse(Extension::answers('redact', 'pcre'), 'it has another version');
        self::assertFalse(Extension::answers('redact', 'nobody'), 'it is not loaded');
        self::assertSame(
            \extension_loaded('lunarlight'),
            Extension::answers('redact'),
            'the extension of this version answers where it is loaded',
        );
    }

    public function testNoExtensionIsAskedWhileThePackageMakesItsOwn(): void
    {
        \defined('JSON_REDACT_VERSION') || \define('JSON_REDACT_VERSION', Extension::VERSION);
        self::assertTrue(Extension::answers('redact', 'json'));

        $inside = Extension::without(static fn(): array => [
            Extension::answers('redact', 'json'),
            Extension::without(static fn(): bool => Extension::answers('redact', 'json')),
            Extension::answers('redact', 'json'),
        ]);

        self::assertSame([false, false, false], $inside, 'the one inside leaves the one around it as it was');
        self::assertTrue(Extension::answers('redact', 'json'), 'and afterwards it is asked again');
        try {
            Extension::without(static fn() => throw new RuntimeException('failed'));
        } catch (RuntimeException) {
            self::assertTrue(Extension::answers('redact', 'json'), 'also when what was made failed');
        }
    }
}
