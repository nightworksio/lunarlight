<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Tests;

use Lunarlight\Yaml\Edit;
use Lunarlight\Yaml\Node;
use Lunarlight\Yaml\Options;
use Lunarlight\Yaml\Yaml;
use PHPUnit\Framework\TestCase;

final class BlockTest extends TestCase
{
    /**
     * `text` with the value at `path`, keys and indexes split at `.`, set to `value`, after checking
     * that what is written reads back as `value`. The empty path names the document's own value.
     */
    private static function written(string $text, string $path, string $value): string
    {
        $steps = $path === '' ? [] : explode('.', $path);
        $written = Edit::set($text, $steps, $value);
        $node = Yaml::read($written)->root();
        foreach ($steps as $step) {
            $next = ctype_digit($step) ? $node->item((int) $step) : $node->get($step);
            self::assertInstanceOf(Node::class, $next);
            $node = $next;
        }
        self::assertSame($value, $node->asString(), $written);

        return $written;
    }

    public function testATextWrittenOverALiteralBlockStaysOneAtItsColumn(): void
    {
        self::assertSame(
            "title: |\n    c\n    d\nx: y\n",
            self::written("title: |\n    a\n    b\nx: y\n", 'title', "c\nd\n"),
        );
    }

    public function testTheChompingIndicatorSaysHowTheNewTextEnds(): void
    {
        $text = "a: |+\n  x\n\nb: 1\n";
        self::assertSame("a: |-\n  y\n\nb: 1\n", self::written($text, 'a', 'y'));
        self::assertSame("a: |\n  y\n\nb: 1\n", self::written($text, 'a', "y\n"));
        $text = "a: |-\n  x\nb: 1\n";
        self::assertSame("a: |+\n  y\n\nb: 1\n", self::written($text, 'a', "y\n\n"));
        self::assertSame("a: |+\n  y\n\n\nb: 1\n", self::written($text, 'a', "y\n\n\n"));
    }

    public function testATextOfNothingOrOfLineEndsAloneIsABlockOfNoLines(): void
    {
        $text = "a: |\n  x\nb: 1\n";
        self::assertSame("a: |-\nb: 1\n", self::written($text, 'a', ''));
        self::assertSame("a: |+\n\nb: 1\n", self::written($text, 'a', "\n"));
        self::assertSame("a: |+\n\n\nb: 1\n", self::written($text, 'a', "\n\n"));
    }

    public function testATextThatKeepsItsLineEndsIsQuotedWhereBlankLinesFollow(): void
    {
        self::assertSame("a: \"y\\n\\n\"\n \nb: 1\n", self::written("a: |\n  x\n \nb: 1\n", 'a', "y\n\n"));
    }

    public function testTheCommentAfterTheMarkStays(): void
    {
        self::assertSame("a: |  # kept\n  y\n  z\nb: 1\n", self::written("a: |-  # kept\n  x\nb: 1\n", 'a', "y\nz\n"));
    }

    public function testALineThatStartsWithASpaceIsCountedFromWhatHoldsTheBlock(): void
    {
        $text = "a:\n  b: |\n      x\n";
        self::assertSame("a:\n  b: |4\n        y\n", self::written($text, 'a.b', "  y\n"));
        self::assertSame("a:\n  b: |4\n\n        y\n", self::written($text, 'a.b', "\n  y\n"));
        $text = "- |\n  x\n- a: |\n    x\n";
        self::assertSame("- |2\n   y\n- a: |\n    x\n", self::written($text, '0', " y\n"));
        self::assertSame("- |\n  x\n- a: |2\n     y\n", self::written($text, '1.a', " y\n"));
    }

    public function testAnIndentationIndicatorIsKept(): void
    {
        self::assertSame("a: |2\n  y\n", self::written("a: |2-\n   x\n", 'a', "y\n"));
        self::assertSame("a:\n- |1-\n y\n", self::written("a:\n- |1\n  x\n", 'a.0', 'y'));
    }

    public function testABlockOfNoLinesWritesItsLinesAStepDeeperThanWhatHoldsIt(): void
    {
        self::assertSame("a: |\n  x\nb: 1\n", self::written("a: |\nb: 1\n", 'a', "x\n"));
        self::assertSame("c:\n  a: |\n    x\n  b: 1\n", self::written("c:\n  a: |-\n  b: 1\n", 'c.a', "x\n"));
    }

    public function testEveryLineOfTheOldBlockIsWrittenOver(): void
    {
        self::assertSame("a: |-\n  y\nb: 1\n", self::written("a: |\n  x\n     \n\n  # z\nb: 1\n", 'a', 'y'));
        self::assertSame("a: |\n  y\nb: 1\n", self::written("a: |\n  x\n     \nb: 1\n", 'a', "y\n"));
    }

    public function testABlockAtTheEndOfTheTextEndsItsEmptyLines(): void
    {
        self::assertSame("a: |\n  y", self::written("a: |\n  x", 'a', "y\n"));
        self::assertSame("a: |-\n  y", self::written("a: |\n  x", 'a', 'y'));
        self::assertSame("a: |+\n  y\n\n", self::written("a: |\n  x", 'a', "y\n\n"));
        self::assertSame("a: |+\n\n", self::written("a: |\n  x", 'a', "\n"));
        self::assertSame("a: |+\n  y\n\n", self::written("a: |\n  x\n", 'a', "y\n\n"));
    }

    public function testTheLinesEndAsTheTextSFirstLineDoes(): void
    {
        self::assertSame(
            "a: |\r\n  c\r\n  d\r\nb: 1\r\n",
            self::written("a: |\r\n  x\r\n  y\r\nb: 1\r\n", 'a', "c\nd\n"),
        );
    }

    public function testATagSPlaceIsTakenByTheBlock(): void
    {
        self::assertSame("a: |\n  y\n", Edit::set("a: !t |\n  x\n", ['a'], "y\n", new Options()->tags(true)));
    }

    public function testATextABlockCannotHoldThereIsWrittenAsAnyOtherIs(): void
    {
        $text = "a: |\n  x\nb: 1\n";
        self::assertSame("a: \"y\\r\\n\"\nb: 1\n", self::written($text, 'a', "y\r\n"));
        self::assertSame("a: \"y\\a\\n\"\nb: 1\n", self::written($text, 'a', "y\x07\n"));
        self::assertSame("\"y\\n\"\n", self::written("|\n  x\n", '', "y\n"));
        self::assertSame("-\n  \"y\\n\"\n", self::written("-\n  |\n   x\n", '0', "y\n"));
        $deep = "a:\n  b:\n    c:\n      d:\n        e: |\n                  x\n";
        self::assertSame(
            "a:\n  b:\n    c:\n      d:\n        e: \" y\\n\"\n",
            self::written($deep, 'a.b.c.d.e', " y\n"),
        );
    }

    public function testAFoldedBlockIsWrittenOverAsBefore(): void
    {
        self::assertSame("a: y\nb: 1\n", self::written("a: >\n  x\nb: 1\n", 'a', 'y'));
    }

    public function testATabAfterTheMarginIsPartOfALine(): void
    {
        self::assertSame("a: |\n  \ty\n", self::written("a: |\n  x\n", 'a', "\ty\n"));
    }
}
