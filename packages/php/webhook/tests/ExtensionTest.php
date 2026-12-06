<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Tests;

use Lunarlight\Webhook\Internal\Extension;
use PHPUnit\Framework\TestCase;
use RuntimeException;

final class ExtensionTest extends TestCase
{
    public function testOnlyALoadedExtensionOfThisVersionAnswers(): void
    {
        self::assertFalse(Extension::answers('json'), 'it has no such component');
        \define('JSON_WEBHOOK_VERSION', Extension::VERSION);
        \define('PCRE_WEBHOOK_VERSION', Extension::VERSION . '1');
        \define('NOBODY_WEBHOOK_VERSION', Extension::VERSION);

        self::assertTrue(Extension::answers('json'));
        self::assertFalse(Extension::answers('pcre'), 'it has another version');
        self::assertFalse(Extension::answers('nobody'), 'it is not loaded');
        self::assertSame(\extension_loaded('lunarlight'), Extension::answers(), 'the extension of this version answers where it is loaded');
    }

    public function testNoExtensionIsAskedWhileThePackageMakesItsOwn(): void
    {
        \defined('JSON_WEBHOOK_VERSION') || \define('JSON_WEBHOOK_VERSION', Extension::VERSION);
        self::assertTrue(Extension::answers('json'));

        $inside = Extension::without(static fn(): array => [
            Extension::answers('json'),
            Extension::without(static fn(): bool => Extension::answers('json')),
            Extension::answers('json'),
        ]);

        self::assertSame([false, false, false], $inside, 'the one inside leaves the one around it as it was');
        self::assertTrue(Extension::answers('json'), 'and afterwards it is asked again');
        try {
            Extension::without(static fn() => throw new RuntimeException('failed'));
        } catch (RuntimeException) {
            self::assertTrue(Extension::answers('json'), 'also when what was made failed');
        }
    }
}
