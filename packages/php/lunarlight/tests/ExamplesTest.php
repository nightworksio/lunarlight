<?php

declare(strict_types=1);

namespace Lunarlight\Package\Tests;

use PHPUnit\Framework\TestCase;

/** The scripts of examples/, which the documentation shows, print what it says they print. */
final class ExamplesTest extends TestCase
{
    public function testASecretAndATextThatHoldsItArePrintedWithoutItsValue(): void
    {
        self::assertSame(
            'connecting with [REDACTED:DATABASE_PASSWORD]' . PHP_EOL
            . 'login failed for [REDACTED:DATABASE_PASSWORD]' . PHP_EOL,
            self::printed('redact.php'),
        );
    }

    public function testALineOfALogIsWrittenWithoutItsCredentials(): void
    {
        self::assertStringContainsString(
            'app.ERROR: password=[REDACTED] {"token":"[REDACTED]","user":7} []',
            self::printed('log.php'),
        );
    }

    /** What the script `name` of examples/ prints. */
    private static function printed(string $name): string
    {
        ob_start();
        try {
            require __DIR__ . "/../examples/{$name}";
        } finally {
            $printed = (string) ob_get_clean();
        }

        return $printed;
    }
}
