<?php

declare(strict_types=1);

namespace Lunarlight\Tools\Tests;

use Lunarlight\Tools\Dumps;
use PHPUnit\Framework\TestCase;
use SensitiveParameterValue;

final class DumpsTest extends TestCase
{
    public function testEveryDumpThatReadsPastDebugInfoIsRead(): void
    {
        $private = new class {
            private string $kept = 'hunter2';

            /** @return array{kept: int} */
            public function __debugInfo(): array
            {
                return ['kept' => \strlen($this->kept)];
            }
        };
        self::assertSame(2, substr_count(Dumps::of($private), 'hunter2'), 'exported and cast; it refuses serialize');
        $plain = (object) ['kept' => 'hunter2'];
        self::assertSame(4, substr_count(Dumps::of($plain), 'hunter2'), 'json_encode and serialize too');
    }

    public function testAValueHeldOutOfReachIsShownByNone(): void
    {
        $held = new class {
            public SensitiveParameterValue $kept;

            public function __construct()
            {
                $this->kept = new SensitiveParameterValue('hunter2');
            }
        };
        self::assertStringNotContainsString('hunter2', Dumps::of($held));
        self::assertStringContainsString('SensitiveParameterValue', Dumps::of($held));
    }
}
