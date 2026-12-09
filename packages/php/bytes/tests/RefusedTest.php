<?php

declare(strict_types=1);

namespace Lunarlight\Bytes\Tests;

use Lunarlight\Bytes\Refused;
use Lunarlight\Bytes\RefusedAt;
use PHPUnit\Framework\TestCase;

/** The refusals every package's reader extends: a kind, a sentence, and where it says so, a byte. */
final class RefusedTest extends TestCase
{
    public function testARefusalNamesItsKindAndSaysWhy(): void
    {
        $refused = new class ('bad_text', 'the text is not read') extends Refused {
            public function __construct(string $kind, string $says)
            {
                parent::__construct($kind, $says);
            }
        };
        self::assertSame(['bad_text', 'the text is not read'], [$refused->kind, $refused->getMessage()]);
    }

    public function testARefusalAtAByteSaysWhichAfterWhy(): void
    {
        $refused = new class ('bad_byte', 'a byte is out of place', 7) extends RefusedAt {
            public function __construct(string $kind, string $says, int $at)
            {
                parent::__construct($kind, $says, $at);
            }
        };
        self::assertSame(
            ['bad_byte', 'a byte is out of place, at byte 7', 7],
            [$refused->kind, $refused->getMessage(), $refused->at],
        );
    }
}
