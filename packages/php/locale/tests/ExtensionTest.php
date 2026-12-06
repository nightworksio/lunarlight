<?php

declare(strict_types=1);

namespace Lunarlight\Locale\Tests;

use Lunarlight\Locale\Internal\Extension;
use PHPUnit\Framework\TestCase;

final class ExtensionTest extends TestCase
{
    public function testOnlyALoadedExtensionOfThisVersionAnswers(): void
    {
        self::assertFalse(Extension::answers('json'), 'it has no such component');
        \define('JSON_LOCALE_VERSION', Extension::VERSION);
        \define('PCRE_LOCALE_VERSION', Extension::VERSION . '1');
        \define('NOBODY_LOCALE_VERSION', Extension::VERSION);

        self::assertTrue(Extension::answers('json'));
        self::assertFalse(Extension::answers('pcre'), 'it has another version');
        self::assertFalse(Extension::answers('nobody'), 'it is not loaded');
        self::assertSame(\extension_loaded('lunarlight'), Extension::answers(), 'the extension of this version answers where it is loaded');
    }
}
