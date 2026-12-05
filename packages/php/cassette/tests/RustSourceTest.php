<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Tests;

use Lunarlight\Cassette\Cassette;
use Lunarlight\Cassette\Internal\Credentials;
use Lunarlight\Cassette\Internal\Document;
use Lunarlight\Cassette\Internal\Gate;
use Lunarlight\Cassette\Internal\Marked;
use Lunarlight\Cassette\Scrub;
use Lunarlight\Tools\RustConstants;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/** Every list of words and every limit is the Rust crate's, so the two cannot drift. */
final class RustSourceTest extends TestCase
{
    private const string SOURCE = 'crates/lunarlight-cassette/src';

    /** @return iterable<string, array{string, string, list<string|int>}> */
    public static function constants(): iterable
    {
        yield 'version' => ['lib.rs', 'VERSION', [Cassette::VERSION]];
        yield 'kept headers' => ['scrub.rs', 'KEPT', Scrub::KEPT];
        yield 'credential headers' => ['credentials.rs', 'HEADERS', Credentials::HEADERS];
        yield 'telling length' => ['credentials.rs', 'TELLING', [Credentials::TELLING]];
        yield 'naming members' => ['json.rs', 'NAMING', Document::NAMING];
        yield 'named members' => ['json.rs', 'NAMED', Document::NAMED];
        yield 'longest name' => ['marker.rs', 'LONGEST', [Marked::LONGEST]];
        yield 'depth of readings' => ['leak.rs', 'DEPTH', [Gate::DEPTH]];
    }

    /** @param list<string|int> $php */
    #[DataProvider('constants')]
    public function testTheConstantIsTheRustCrates(string $file, string $name, array $php): void
    {
        self::assertSame(RustConstants::in(self::SOURCE . "/{$file}", $name), $php);
    }

    /** @return iterable<string, array{string, string, int}> */
    public static function shifted(): iterable
    {
        yield 'longest file' => ['lib.rs', 'LONGEST', Cassette::LONGEST];
        yield 'longest body' => ['scrub.rs', 'LONGEST_BODY', Scrub::LONGEST_BODY];
    }

    /** A limit Rust writes as a number shifted left: `16 << 20`. */
    #[DataProvider('shifted')]
    public function testTheLimitIsTheRustCrates(string $file, string $name, int $php): void
    {
        [$number, $by] = RustConstants::in(self::SOURCE . "/{$file}", $name);
        self::assertIsInt($number);
        self::assertIsInt($by);
        self::assertSame($number << $by, $php);
    }
}
