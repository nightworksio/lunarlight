<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Tests;

use LogicException;
use Lunarlight\Cassette\Secret;
use PHPUnit\Framework\TestCase;

/** A secret is shown as its redaction wherever its value could be written. */
final class SecretTest extends TestCase
{
    public function testASecretIsShownAsItsRedactionWhereverAValueWouldBe(): void
    {
        $named = Secret::named('API_TOKEN', 'hunter2');
        self::assertSame(
            ['hunter2', '[REDACTED:API_TOKEN]', '"[REDACTED:API_TOKEN]"'],
            [$named->expose(), (string) $named, json_encode($named)],
        );
        self::assertSame(['name' => 'API_TOKEN', 'value' => '[REDACTED:API_TOKEN]'], $named->__debugInfo());
        $unnamed = Secret::of('hunter2');
        self::assertSame(['[REDACTED]', '"[REDACTED]"'], [(string) $unnamed, json_encode($unnamed)]);
        self::assertSame(['name' => null, 'value' => '[REDACTED]'], $unnamed->__debugInfo());
        $dumped = print_r($named, true) . var_export($named, true) . print_r($unnamed, true);
        self::assertStringNotContainsString('hunter2', $dumped);
    }

    public function testASecretIsNotSerialised(): void
    {
        $this->expectException(LogicException::class);
        serialize(Secret::of('hunter2'));
    }
}
