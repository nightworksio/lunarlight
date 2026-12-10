<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Tests;

use Lunarlight\Cassette\Cassette;
use Lunarlight\Cassette\Internal\Credentials;
use Lunarlight\Cassette\Internal\Document;
use Lunarlight\Cassette\Internal\Marked;
use Lunarlight\Cassette\Limits;
use Lunarlight\Cassette\Scrub;
use Lunarlight\Tools\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/** Every list of words and every limit is the Rust crate's table, so the two cannot drift. */
final class TablesTest extends TestCase
{
    /** @return iterable<string, array{string, mixed}> */
    public static function constants(): iterable
    {
        yield 'version' => ['VERSION', Cassette::VERSION];
        yield 'kept headers' => ['KEPT', Scrub::KEPT];
        yield 'credential headers' => ['HEADERS', Credentials::HEADERS];
        yield 'telling length' => ['TELLING', Credentials::TELLING];
        yield 'naming members' => ['NAMING', Document::NAMING];
        yield 'named members' => ['NAMED', Document::NAMED];
        yield 'longest name' => ['MOST_MARKER_CHARS', Marked::MOST_MARKER_CHARS];
        yield 'longest body' => ['MOST_BODY_BYTES', Scrub::MOST_BODY_BYTES];
        yield 'default limits' => ['LIMITS', ['bytes' => new Limits()->mostBytes()]];
    }

    #[DataProvider('constants')]
    public function testTheConstantIsTheRustCrates(string $name, mixed $php): void
    {
        self::assertSame(Tables::of('cassette')[$name] ?? null, $php);
    }
}
