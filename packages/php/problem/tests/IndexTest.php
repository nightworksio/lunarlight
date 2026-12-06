<?php

declare(strict_types=1);

namespace Lunarlight\Problem\Tests;

use Lunarlight\Problem\Code;
use Lunarlight\Problem\Index;
use Lunarlight\Problem\NotAnIndex;
use Lunarlight\Problem\Reason;
use Lunarlight\Problem\Refusal;
use Lunarlight\Problem\Refused;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class IndexTest extends TestCase
{
    private const string FILE = <<<'JSON'
        {
          "version": 1,
          "codes": [
            {"code":"AB-1","type":"https://a.example/e#ab-1","status":400,"title":"One","docs":"Docs \"one\" é/~."},
            {"code":"E9","type":"https://a.example/e#e9","status":409,"title":"Nine","docs":"Nine.\n","retired":"2.0"},
            {"code":"E10","type":"https://a.example/e#e10","status":503,"title":"Ten","docs":"Docs ten."}
          ]
        }
        JSON . "\n";

    private const string PAGE = <<<'MD'
        # Errors

        Every error code there is or has been. A code is never given to another
        problem, so it is the thing to search for.

        ## `AB-1`

        **One** (HTTP 400)

        Docs "one" é/~.

        ## `E9`

        **Nine** (HTTP 409)

        Nine.

        Retired in 2.0: nothing raises it any more.

        ## `E10`

        **Ten** (HTTP 503)

        Docs ten.
        MD . "\n";

    public function testAnIndexIsWrittenACodeToALineByFamilyAndNumberAndReadBack(): void
    {
        $file = str_replace('~', "\u{2028}", self::FILE);
        self::assertSame($file, (string) self::index());
        self::assertEquals(self::index(), Index::read($file));
        self::assertSame("{\n  \"version\": 1,\n  \"codes\": [\n  ]\n}\n", (string) Index::of());
        self::assertEquals(Index::of(), Index::read((string) Index::of()));
    }

    public function testAPageHasAHeadingForEachCodeTheRetiredAmongThem(): void
    {
        self::assertSame(str_replace('~', "\u{2028}", self::PAGE), self::index()->page());
        $page = Index::of(Code::declare('i', 'A', 400, 'T', "\u{2003} D\n\u{85}"))->page();
        self::assertSame("**T** (HTTP 400)\n\nD\n", substr($page, -20));
    }

    public function testCodesSortByFamilyAndThenByTheNumberTheyEndIn(): void
    {
        $beyond = 'A18446744073709551616';
        $largest = 'A018446744073709551615';
        $shorter = 'A9999999999999999999';
        $codes = ['B', 'A10', 'A9', 'A', 'A09', 'A1.5', 'A1.', 'AB1', $beyond, $largest, $shorter, 'A2'];
        $index = Index::of(...array_map(static fn(string $code): Code => self::code($code, 'T', 'D'), $codes));
        self::assertSame(
            ['A', $beyond, 'A2', 'A9', 'A09', 'A10', $shorter, $largest, 'A1.', 'A1.5', 'AB1', 'B'],
            array_map(static fn(Code $code): string => $code->code, $index->codes()),
        );
        $named = self::code('A', 'T', 'D');
        self::assertSame([$named], Index::of(...['named' => $named])->codes(), 'sorting numbers the codes from 0');
    }

    public function testACodeIsFoundByItsNameWhileItIsRaised(): void
    {
        self::assertSame('Ten', self::index()->code('E10')?->title);
        self::assertNull(self::index()->code('E9'), 'it is retired');
        self::assertNull(self::index()->code('e10'));
    }

    public function testAnIndexMayFollowItselfAndTheEmptyOne(): void
    {
        $index = self::index();
        self::assertSame($index, $index->after(Index::of()));
        self::assertSame($index, $index->after($index));
    }

    public function testEveryWayAnIndexMayNotFollowThePublishedOneIsSaid(): void
    {
        $published = self::index();
        $now = Index::of(
            self::code('AB-1', 'Another', 'Other docs.'),
            self::code('E9', 'Nine', 'Nine.\n'),
            self::code('e9', 'Nine', 'D'),
            self::code('X', 'T', 'D', 200),
            self::code('E10', 'Ten', 'Docs ten.'),
        );
        $refused = self::refused($now, $published);
        self::assertEquals(
            [
                new Refusal(Reason::Unexplained, 'X'),
                new Refusal(Reason::Twice, 'e9'),
                new Refusal(Reason::Reused, 'AB-1'),
                new Refusal(Reason::Revived, 'E9'),
            ],
            $refused->refusals,
        );
        self::assertSame(implode("\n", [
            '"X" explains nothing: a code is letters, digits, - and _, its status is from 400 to 599,'
                . ' and its title and docs are not blank',
            'e9 is declared more than once; give each problem a code of its own',
            'AB-1 has another title and other docs than were published; give a new problem a code of its own,'
                . ' or reword one at a time',
            'E9 was retired and is raised again; give the problem a code of its own',
        ]), $refused->getMessage());
        $gone = self::refused(Index::of(), $published);
        self::assertSame(
            'AB-1 was published and is gone; declare it again, and say when it was retired',
            (string) $gone->refusals[0],
        );
        self::assertCount(3, $gone->refusals);
    }

    public function testATitleOrTheDocsMayBeRewordedOneAtATime(): void
    {
        $published = Index::of(self::code('A', 'T', 'D'));
        foreach ([self::code('A', 'T2', 'D'), self::code('A', 'T', 'D2')] as $reworded) {
            self::assertSame([$reworded], Index::of($reworded)->after($published)->codes());
        }
        $retired = Index::of(self::code('A', 'T', 'D', 400, '2.0'));
        $again = Index::of(self::code('A', 'T', 'D', 400, '3.0'));
        self::assertCount(1, $again->after($retired)->codes(), 'it stays retired');
        self::assertCount(1, $retired->after($published)->codes(), 'it is retired');
    }

    public function testEveryCodeIsCheckedOnceAgainstAllThoseBeforeIt(): void
    {
        $file = (string) Index::of(self::code('A1', 'T', 'D'), self::code('a1', 'T', 'D'), self::code('A1', 'T', 'D'));
        $twice = self::refused(Index::read($file), Index::of());
        self::assertEquals([new Refusal(Reason::Twice, 'A1'), new Refusal(Reason::Twice, 'a1')], $twice->refusals);
    }

    /** @return iterable<string, array{string, string}> */
    public static function unread(): iterable
    {
        $code = '{"code":"A","type":"t","status":400,"title":"T","docs":"D"';
        yield 'not JSON' => ['{', 'it is not JSON'];
        yield 'not an object' => ['[]', 'the index is not an object'];
        yield 'no version' => ['{"codes":[]}', 'the index has no version'];
        yield 'no codes' => ['{"version":1}', 'the index has no codes'];
        yield 'more' => ['{"version":1,"codes":[],"more":1}', 'the index has a more, which an index does not'];
        yield 'another version' => ['{"version":2,"codes":[]}', 'only an index of version 1 is read here'];
        yield 'a version as text' => ['{"version":"1","codes":[]}', 'only an index of version 1'];
        yield 'codes not a list' => ['{"version":1,"codes":{}}', 'its codes are not a list'];
        yield 'a code not an object' => ['{"version":1,"codes":[1]}', 'a code is not an object'];
        yield 'a code without docs' => [
            '{"version":1,"codes":[{"code":"A","type":"t","status":400,"title":"T"}]}',
            'a code has no docs',
        ];
        yield 'a code with more' => ['{"version":1,"codes":[' . $code . ',"more":1}]}', 'a code has a more'];
        yield 'a code as a number' => [
            '{"version":1,"codes":[{"code":1,"type":"t","status":400,"title":"T","docs":"D"}]}',
            'the code of a code is not a text',
        ];
        yield 'a type as a number' => [
            '{"version":1,"codes":[{"code":"A","type":1,"status":400,"title":"T","docs":"D"}]}',
            'the type of a code is not a text',
        ];
        yield 'a title as a number' => [
            '{"version":1,"codes":[{"code":"A","type":"t","status":400,"title":1,"docs":"D"}]}',
            'the title of a code is not a text',
        ];
        yield 'docs as a number' => [
            '{"version":1,"codes":[{"code":"A","type":"t","status":400,"title":"T","docs":1}]}',
            'the docs of a code is not a text',
        ];
        yield 'a status as text' => [
            '{"version":1,"codes":[{"code":"A","type":"t","status":"400","title":"T","docs":"D"}]}',
            'the status of a code is not a status',
        ];
        yield 'a status as a fraction' => [
            '{"version":1,"codes":[{"code":"A","type":"t","status":400.0,"title":"T","docs":"D"}]}',
            'not a status',
        ];
        yield 'a status below zero' => [
            '{"version":1,"codes":[{"code":"A","type":"t","status":-1,"title":"T","docs":"D"}]}',
            'not a status',
        ];
        yield 'a status too large' => [
            '{"version":1,"codes":[{"code":"A","type":"t","status":65536,"title":"T","docs":"D"}]}',
            'not a status',
        ];
        yield 'retired as a number' => [
            '{"version":1,"codes":[' . $code . ',"retired":2}]}',
            'when a code was retired is not a text',
        ];
    }

    #[DataProvider('unread')]
    public function testWhatIsNotAnIndexIsRefusedAndSaysWhy(string $file, string $why): void
    {
        try {
            Index::read($file);
            self::fail('it is read');
        } catch (NotAnIndex $refused) {
            self::assertStringStartsWith('this is not an error index: ', $refused->getMessage());
            self::assertStringContainsString($why, $refused->getMessage());
        }
    }

    public function testAnIndexOfStatusesAtTheEdgesAndNoRetirementIsRead(): void
    {
        $read = Index::read('{"version":1,"codes":['
            . '{"code":"A","type":"t","status":0,"title":"T","docs":"D","retired":null},'
            . '{"code":"B","type":"t","status":65535,"title":"T","docs":"D"}]}');
        self::assertSame([0, 65535], array_map(static fn(Code $code): int => $code->status, $read->codes()));
        self::assertNull($read->codes()[0]->retired);
    }

    private static function index(): Index
    {
        return Index::of(
            Code::declare('https://a.example/e', 'E10', 503, 'Ten', 'Docs ten.'),
            Code::declare('https://a.example/e', 'E9', 409, 'Nine', "Nine.\n", '2.0'),
            Code::declare('https://a.example/e', 'AB-1', 400, 'One', "Docs \"one\" é/\u{2028}."),
        );
    }

    private static function code(
        string $code,
        string $title,
        string $docs,
        int $status = 400,
        ?string $retired = null,
    ): Code {
        return Code::published($code, "i#{$code}", $status, $title, $docs, $retired);
    }

    private static function refused(Index $now, Index $published): Refused
    {
        try {
            $now->after($published);
        } catch (Refused $refused) {
            return $refused;
        }
        self::fail('it is not refused');
    }
}
