<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Redact\Redactor;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Stopped;
use Lunarlight\Trace\Endpoint;
use Lunarlight\Trace\Tracer;
use PHPUnit\Framework\TestCase;

/**
 * The numbers of an attribute that is a list: a whole number among floats is the float nearest it,
 * as a collector takes a list of one type alone.
 */
final class TraceNumbersTest extends TestCase
{
    public function testAWholeNumberAmongFloatsIsTheFloatNearestIt(): void
    {
        $endpoint = Endpoint::json(new Secret('https://collector.example/v1/traces'));
        $tracer = new Tracer('notes', $endpoint, new Redactor());
        $span = $tracer->begin('sizes', clock: Stopped::at('2027-01-15T08:00:00Z'));
        self::assertNotNull($span);
        $wholes = [3, -3, 4_294_967_299, PHP_INT_MAX, PHP_INT_MIN];
        $span->set('sizes', [...$wholes, 0.5]);
        $span->end(Stopped::at('2027-01-15T08:00:01Z'));
        $export = $tracer->take();
        self::assertNotNull($export);
        preg_match_all('/"doubleValue":([^}]+)}/', $export->body(), $written);
        self::assertSame([...array_map(floatval(...), $wholes), 0.5], array_map(floatval(...), $written[1]));
    }
}
