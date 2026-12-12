<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Locale\Fault;
use PHPUnit\Framework\TestCase;

/**
 * `Fault`, `TagError` and `Spelling` of `Lunarlight\Locale\`, which the extension declares: a
 * refusal says what the engine says of it, whether the engine or a caller makes it.
 */
final class LocaleClassesTest extends TestCase
{
    public function testEachFaultIsNamedAsTheEngineNamesIt(): void
    {
        self::assertSame(
            ['too_long', 'malformed', 'repeated', 'unregistered', 'unspellable', 'no_likely_subtags', 'not_utf8'],
            array_column(Fault::cases(), 'value'),
        );
    }
}
