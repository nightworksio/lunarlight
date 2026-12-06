<?php

declare(strict_types=1);

namespace Lunarlight\Secret\Tests;

use Lunarlight\Secret\Secret;
use Lunarlight\Tools\RustConstants;
use PHPUnit\Framework\TestCase;
use ReflectionClassConstant;

/** The marker is the Rust crate's, so a scan for one finds what either language took out. */
final class RustSourceTest extends TestCase
{
    private const string SOURCE = 'crates/lunarlight-secret/src/secret.rs';

    public function testTheMarkerIsTheRustCrates(): void
    {
        self::assertSame(RustConstants::in(self::SOURCE, 'REDACTED'), [Secret::REDACTED]);
        self::assertSame(
            RustConstants::in(self::SOURCE, 'NAMED'),
            [(new ReflectionClassConstant(Secret::class, 'NAMED'))->getValue()],
        );
    }
}
