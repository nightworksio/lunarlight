<?php

declare(strict_types=1);

namespace Lunarlight\Http\Tests;

use Lunarlight\Http\Reference;
use Lunarlight\Tools\Dumps;
use PHPUnit\Framework\TestCase;

/**
 * A reference's parts, its scheme where its text opens with a colon, the dot segments RFC 3986
 * takes out, and the dumps that show none of its parts but the scheme.
 */
final class ReferenceTest extends TestCase
{
    public function testAColonFirstIsNoScheme(): void
    {
        $parts = Reference::split(':a');
        self::assertSame([null, ':a'], [$parts->scheme(), $parts->path()]);
        self::assertSame('x', Reference::split('x:')->scheme());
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

    public function testNoDumpShowsAPartButTheScheme(): void
    {
        $parts = Reference::split('https://u:hunter2@a.example/hunter3?hunter4#hunter5');
        self::assertSame(
            ['https', 'u:hunter2@a.example', '/hunter3', 'hunter4', 'hunter5'],
            [$parts->scheme(), $parts->authority(), $parts->path(), $parts->query(), $parts->fragment()],
        );
        self::assertSame(0, preg_match('/hunter/', print_r($parts, true) . Dumps::of($parts)));
    }
}
