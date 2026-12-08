<?php

declare(strict_types=1);

namespace Lunarlight\Http\Tests;

use Lunarlight\Http\Reference;
use PHPUnit\Framework\TestCase;

/** A reference's scheme where its text opens with a colon, and the dot segments RFC 3986 takes out. */
final class ReferenceTest extends TestCase
{
    public function testAColonFirstIsNoScheme(): void
    {
        $parts = Reference::split(':a');
        self::assertSame([null, ':a'], [$parts->scheme, $parts->path]);
        self::assertSame('x', Reference::split('x:')->scheme);
    }

    public function testADotDotSegmentTakesOutTheSegmentBeforeIt(): void
    {
        foreach ([
            'x:ab/../c' => 'x:/c',
            'x:a/../b' => 'x:/b',
            'x:/a//../b' => 'x:/a/b',
            'x:/a/b/../../c' => 'x:/c',
            'x:/a/./b/.' => 'x:/a/b/',
            'x:a' => 'x:a',
        ] as $reference => $resolved) {
            self::assertSame($resolved, Reference::resolve('y:/base', $reference), $reference);
        }
    }
}
