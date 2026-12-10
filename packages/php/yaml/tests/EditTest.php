<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Tests;

use Lunarlight\Yaml\Edit;
use Lunarlight\Yaml\Internal\Walker;
use Lunarlight\Yaml\Limits;
use Lunarlight\Yaml\Options;
use Lunarlight\Yaml\Yaml;
use Lunarlight\Yaml\YamlError;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\RunInSeparateProcess;
use PHPUnit\Framework\TestCase;
use RuntimeException;

final class EditTest extends TestCase
{
    /** A configuration a person keeps, with a comment for every setting. */
    private const string KEPT = "# Where each curator is reached.\nsonarr:\n  main:\n"
        . "    base_url: http://sonarr:8989 # the address inside the stack\n    api_key: old\n"
        . "    include:\n      - template: sonarr-quality-definition-series\n\n# Film.\nradarr:\n  main:\n"
        . "    base_url: 'http://radarr:7878'\n    api_key: \"old\"\n";

    /** @return list<string> */
    private static function path(string $path): array
    {
        return $path === '' ? [] : explode('.', $path);
    }

    private static function refusal(string $text, string $path, bool $put = false): string
    {
        try {
            $put ? Edit::put($text, self::path($path), 1) : Edit::set($text, self::path($path), 1);
        } catch (YamlError $error) {
            return $error->kind;
        }
        throw new RuntimeException('the edit was made');
    }

    public function testAValueSetChangesItsOwnBytesAndNoOthers(): void
    {
        self::assertSame(
            str_replace('http://sonarr:8989 #', 'http://other:8989 #', self::KEPT),
            Edit::set(self::KEPT, ['sonarr', 'main', 'base_url'], 'http://other:8989'),
        );
        $radarr = ['radarr', 'main', 'base_url'];
        $quoted = Edit::set(self::KEPT, $radarr, "http://it's:1");
        self::assertStringContainsString("base_url: 'http://it''s:1'\n", $quoted);
        self::assertStringContainsString("base_url: \"x\\ny\"\n", Edit::set(self::KEPT, $radarr, "x\ny"));
        $key = ['radarr', 'main', 'api_key'];
        self::assertStringContainsString("api_key: \"a\\\"b\"\n", Edit::set(self::KEPT, $key, 'a"b'));
    }

    /** @return iterable<array{string, string}> */
    public static function plainOrQuoted(): iterable
    {
        yield ['yes', 'yes'];
        yield ['true', "'true'"];
        yield ['12', "'12'"];
        yield ['~', "'~'"];
        yield ['', "''"];
        yield ['a: b', "'a: b'"];
        yield ['- item', "'- item'"];
        yield ["tab\there", "'tab\there'"];
        yield ["bell\x07", '"bell\a"'];
        yield ['a ', "'a '"];
        yield ['a:', "'a:'"];
        yield ['a #b', "'a #b'"];
        yield ['...', "'...'"];
        yield ["\u{1}\u{7F}\u{85}\u{2028}\u{FEFF}é", '"\x01\x7f\x85\u2028\ufeffé"'];
        yield ['9223372036854775808', "'9223372036854775808'"];
    }

    #[DataProvider('plainOrQuoted')]
    public function testAPlainValueIsQuotedWhereItWouldReadAsSomethingElse(string $value, string $spelled): void
    {
        $written = Edit::set("a: x\n", ['a'], $value);
        self::assertSame("a: {$spelled}\n", $written);
        self::assertSame($value, Yaml::read($written)->root()->get('a')?->asString());
    }

    public function testATypedValueIsWrittenPlainlyAndTheSameValueIsLeftAsItIs(): void
    {
        self::assertSame("a: -8\n", Edit::set("a: 'x'\n", ['a'], -8));
        self::assertSame("a: true\n", Edit::set("a: \"x\"\n", ['a'], true));
        self::assertSame("a: false\n", Edit::set("a: x\n", ['a'], false));
        self::assertSame("a: null\n", Edit::set("a: x\n", ['a'], null));
        self::assertSame("a: 'x' # c\n", Edit::set("a: 'x' # c\n", ['a'], 'x'));
        self::assertSame("a: ~\n", Edit::set("a: ~\n", ['a'], null));
        self::assertSame("a: TRUE\n", Edit::set("a: TRUE\n", ['a'], true));
        self::assertSame("a: 0x10\n", Edit::set("a: 0x10\n", ['a'], 16));
        self::assertSame("a: 1\n", Edit::set("a: '1'\n", ['a'], 1));
    }

    /**
     * A quoted value ends at its closing quote however many escapes it holds, also by PCRE without
     * its JIT, where a pattern that repeats them gives up and the comment after it went too. A
     * pattern compiled before keeps its JIT, so this has a process of its own.
     */
    #[RunInSeparateProcess]
    public function testAQuotedValueEndsAtItsQuoteHoweverManyEscapesItHolds(): void
    {
        ini_set('pcre.jit', '0');
        self::assertSame("a: 'x' # c\n", Edit::set("a: 'it''s' # c\n", ['a'], 'x'));
        self::assertSame("a: \"x\" # c\n", Edit::set("a: \"\\\" # \\\\\" # c\n", ['a'], 'x'));
        self::assertSame("a: 'x' # c\n", Edit::set("a: '" . str_repeat("a''", 345_000) . "' # c\n", ['a'], 'x'));
    }

    public function testAValueWrittenAsNothingIsWrittenAfterItsColon(): void
    {
        self::assertSame("a: x\nb: 1\n", Edit::set("a:\nb: 1\n", ['a'], 'x'));
        self::assertSame("a: 1 # why\n", Edit::set("a: # why\n", ['a'], 1));
        self::assertSame("- x\n- b\n", Edit::set("- \n- b\n", ['0'], 'x'));
        self::assertSame("- x\n- b\n", Edit::set("-\n- b\n", ['0'], 'x'));
        self::assertSame("{a: 2 , b: 1}\n", Edit::set("{a: , b: 1}\n", ['a'], 2));
        self::assertSame("? a\n", Edit::set("? a\n", ['a'], null));
        self::assertSame('no_path', self::refusal("? a\nb: 1\n", 'a'));
        self::assertSame('no_path', self::refusal("{a}\n", 'a'));
        // The next key begins with a `:` that is no indicator.
        self::assertSame('no_path', self::refusal("? a\n:b: 1\n", 'a'));
        self::assertSame('no_path', self::refusal("? a\r\n:b *b:", 'a'));
        self::assertSame('no_path', self::refusal("--- \n...\n", ''));
        self::assertSame('no_path', self::refusal("---\n# alone", ''));
        self::assertSame("- 1 # why\n- b\n", Edit::set("- # why\n- b\n", ['0'], 1));
        self::assertSame("? a\n? b\nc:\nd: 1\n", Edit::put("? a\n? b\nc:\n", ['d'], 1));
        self::assertSame("a:\n  ?\n  d: 1\nb: c\n", Edit::put("a:\n  ?\nb: c\n", ['a', 'd'], 1));
        self::assertSame("%FOO \u{1F600} b\n--- null\n", Edit::set("%FOO \u{1F600} b\n--- a\n", [], null));
        self::assertSame("%YAML 1.2 # \u{e9}\n--- 1\n", Edit::set("%YAML 1.2 # \u{e9}\n--- a\n", [], 1));
    }

    public function testABlockScalarIsReplacedAndTheLinesAfterItStay(): void
    {
        $block = "a: |\n  one\n  two\n\n# next\nb: 1\n";
        self::assertSame("a: |-\n  three\n\n# next\nb: 1\n", Edit::set($block, ['a'], 'three'));
        self::assertSame("a: three\n", Edit::set("a: >-\n  one\n", ['a'], 'three'));
    }

    public function testAValueInAFlowCollectionIsQuotedWhereFlowReadsItOtherwise(): void
    {
        self::assertSame("a: {b: 'd,e'}\n", Edit::set("a: {b: c}\n", ['a', 'b'], 'd,e'));
        self::assertSame("a: [x, z]\n", Edit::set("a: [x, y]\n", ['a', '1'], 'z'));
        self::assertSame("old: new\n", Edit::set("old: x\n", ['old'], 'new'));
        self::assertSame("new\n", Edit::set("old\n", [], 'new'));
    }

    public function testAPathThatLeadsNowhereIsRefusedByWhy(): void
    {
        self::assertSame('no_path', self::refusal("a: 1\n", 'b'));
        self::assertSame('no_path', self::refusal("a: [1]\n", 'a.1'));
        self::assertSame('mismatch', self::refusal("a: [1]\n", 'a.01'));
        self::assertSame('mismatch', self::refusal("a: [1]\n", 'a.x'));
        self::assertSame('mismatch', self::refusal("a: 1\n", 'a.b'));
        self::assertSame('not_scalar', self::refusal("a: {b: 1}\n", 'a'));
        self::assertSame('shared', self::refusal("a: &x 1\nb: *x\n", 'b'));
        self::assertSame('shared', self::refusal("a: &x 1\nb: *x\n", 'a'));
        self::assertSame('shared', self::refusal("a: &x {c: 1}\n", 'a.c'));
        self::assertSame('empty', self::refusal("# nothing\n", 'a'));
        self::assertSame('flow', self::refusal("a: {b: 1}\n", 'a.c', true));
        self::assertSame('flow', self::refusal("a: [b: 1]\n", 'a.0.c', true));
        self::assertSame('no_path', self::refusal("a: [1]\n", 'a.1', true));
        self::assertSame('mismatch', self::refusal("a:\n", 'a.b', true));
        self::assertSame('empty', self::refusal(" \n", '', true));
    }

    public function testTheWalkGoesPastValuesBesideThePath(): void
    {
        $text = "a: &x [1, {b: 2}]\nc: *x\nd:\n  - e: |\n      f\n  - g\nh: i\n";
        self::assertSame(str_replace('h: i', 'h: j', $text), Edit::set($text, ['h'], 'j'));
    }

    public function testAKeyPutIsAddedAfterTheLastMemberOfItsMapping(): void
    {
        self::assertSame(
            str_replace(
                "      - template: sonarr-quality-definition-series\n",
                "      - template: sonarr-quality-definition-series\n    quality: web\n",
                self::KEPT,
            ),
            Edit::put(self::KEPT, ['sonarr', 'main', 'quality'], 'web'),
        );
        $lidarr = ['lidarr', 'main', 'api_key'];
        self::assertSame(self::KEPT . "lidarr:\n  main:\n    api_key: k\n", Edit::put(self::KEPT, $lidarr, 'k'));
        self::assertSame("a:\n    b: 1\n    c:\n        d: 2\n", Edit::put("a:\n    b: 1\n", ['a', 'c', 'd'], 2));
        self::assertSame("a: 1\nb:\n  c: 2\n", Edit::put("a: 1\n", ['b', 'c'], 2));
        self::assertSame("a: 1\r\nb: 2\r\n", Edit::put("a: 1\r\n", ['b'], 2));
        self::assertSame("a: 1\rc: 3\rb: 2\r", Edit::put("a: 1\rc: 3", ['b'], 2));
        self::assertSame("a: 1 # c\nb: 2\n", Edit::put('a: 1 # c', ['b'], 2));
        $kept = "m:\n  a: |+\n    x\n\n# after\n";
        self::assertSame("m:\n  a: |+\n    x\n\n  b: 1\n# after\n", Edit::put($kept, ['m', 'b'], 1));
        self::assertSame("- a: 1\n  c: 3\n- b: 2\n", Edit::put("- a: 1\n- b: 2\n", ['0', 'c'], 3));
        self::assertSame("a: 1\n", Edit::put('', ['a'], 1));
        self::assertSame("# settings\na:\n  b: 1\n", Edit::put('# settings', ['a', 'b'], 1));
        self::assertSame("a: 1\n'<<': 2\n", Edit::put("a: 1\n", ['<<'], 2));
        self::assertSame("a: 1\n'1': 2\n", Edit::put("a: 1\n", ['1'], 2));
        self::assertSame("a: 1\n\"b\\nc\": 2\n", Edit::put("a: 1\n", ["b\nc"], 2));
        self::assertSame("a: 2\n", Edit::put("a: 1\n", ['a'], 2));
    }

    public function testAnEditThatWouldPassTheBoundsIsRefused(): void
    {
        $this->expectExceptionObject(new YamlError(\Lunarlight\Yaml\Reason::TooLarge, '', 8, 8));
        Edit::set("a: 1\n", ['a'], 'longer', new Options()->limits(new Limits()->bytes(8)));
    }

    public function testAnErrorNamesWhereThePathStops(): void
    {
        try {
            Edit::set("a:\n  b: 1\n", ['a', 'c'], null);
            self::fail('the edit was made');
        } catch (YamlError $error) {
            self::assertSame([5, 2], [$error->at, $error->textLine]);
        }
    }

    public function testTheHelpersAnswerAtTheEdgesOfAText(): void
    {
        self::assertSame(0, Walker::index('0'));
        self::assertSame(10, Walker::index('10'));
        self::assertNull(Walker::index(''));
        self::assertNull(Walker::index('99999999999999999999999'));
        self::assertSame(0, Walker::afterLine('a', 0));
        self::assertSame(2, Walker::afterLine("a\nb", 1));
        self::assertSame(3, Walker::afterLine("a\r\nb", 1));
        self::assertSame("\n", Walker::lineEnd('a'));
        self::assertSame("\r\n", Walker::lineEnd("a\r\n"));
        self::assertSame("\r", Walker::lineEnd("a\rb"));
        self::assertTrue(Walker::alike('a: 1', '{a: 1}'));
        self::assertTrue(Walker::alike('a: [1', 'a: [1, '));
        self::assertFalse(Walker::alike('a: [1', 'a: 1'));
        self::assertFalse(Walker::alike("a: |+\n  x\n ", "a: |+\n  x\n \n"));
    }

    public function testAQuotedValueKeepsTheCommentAfterIt(): void
    {
        self::assertSame("a: 'it''s' # c\n", Edit::set("a: 'x''y' # c\n", ['a'], "it's"));
        self::assertSame("a: \"y\" # c\n", Edit::set("a: \"x\\\"\" # c\n", ['a'], 'y'));
    }
}
