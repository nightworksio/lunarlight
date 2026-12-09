<?php

declare(strict_types=1);

namespace Lunarlight\Http\Tests;

use Lunarlight\Http\Authorization;
use PHPUnit\Framework\TestCase;

final class AuthorizationTest extends TestCase
{
    public function testAParameterIsFoundInAnyCaseAndNothingIsShown(): void
    {
        $read = Authorization::parse('Digest username="ana", response="s3cr3t"') ?? self::fail('refused');
        self::assertSame('s3cr3t', $read->parameter('RESPONSE')?->expose());
        self::assertNull($read->parameter('nonce'));
        self::assertNull($read->token68());
        self::assertTrue($read->is('DIGEST'));
        self::assertStringNotContainsString('s3cr3t', print_r($read, true) . var_export($read, true));
        self::assertNull((Authorization::parse('Basic a2V5Oh==') ?? self::fail('refused'))->basic());
        self::assertNull(Authorization::parse('Bearer ' . str_repeat('a', Authorization::MOST_BYTES)));
    }
}
