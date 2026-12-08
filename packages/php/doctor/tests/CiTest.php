<?php

declare(strict_types=1);

namespace Lunarlight\Doctor\Tests;

use Lunarlight\Doctor\Finding;
use Lunarlight\Doctor\Location;
use Lunarlight\Doctor\Report;
use Lunarlight\Secret\Secret;
use PHPUnit\Framework\TestCase;

/** What the vectors do not ask of the renderings for a CI: their defaults, indenting and bytes. */
final class CiTest extends TestCase
{
    private const string SPECIMEN = 'specimen-value-1234';

    private static function report(): Report
    {
        $report = new Report('doctor');
        $report->push('a', 'A', Finding::fail('broken', 'means', 'todo')->at(Location::atLine('a.toml', 3)));
        $report->push('b', 'B', Finding::skip('why')->shown('key', Secret::of(self::SPECIMEN)));

        return $report;
    }

    public function testTheSummaryFitsAStepOfGithubActionsUnlessToldOtherwise(): void
    {
        $report = new Report('doctor');
        $long = str_repeat('x', 100_000);
        for ($at = 0; $at < 20; ++$at) {
            $report->push('big', 'Big', Finding::ok($long));
        }
        $summary = $report->markdown();
        self::assertLessThanOrEqual(Report::STEP_SUMMARY, \strlen($summary));
        self::assertStringEndsWith("\nLeft out to fit in 1048576 bytes: 10 of 20 checks.\n", $summary);
        self::assertSame($report->markdown(1_048_576), $summary);
        self::assertSame('', $report->markdown(0));
    }

    public function testTheLimitIsCountedInBytes(): void
    {
        $report = new Report('é');
        $head = "## é: skip\n\n0 failed, 0 warned, 0 ok, 0 skipped\n";
        self::assertSame($head, $report->markdown(\strlen($head)));
        self::assertSame('', $report->markdown(\strlen($head) - 1));
    }

    public function testTheLogAndTheIssuesAreIndentedByTwoWhereAsked(): void
    {
        $report = self::report();
        foreach ([[$report->sarif(), $report->sarif(pretty: true)], [
            $report->codeQuality(),
            $report->codeQuality(null, true),
        ]] as [$line, $indented]) {
            self::assertStringNotContainsString("\n", $line);
            self::assertStringContainsString("\n  ", $indented);
            self::assertEquals(json_decode($line), json_decode($indented));
        }
        self::assertSame(
            "[\n  {\n    \"description\": \"broken\\nmeans\\ntodo\",",
            substr($report->codeQuality(null, true), 0, 47),
        );
    }

    public function testNoCredentialIsInARenderingForACi(): void
    {
        $report = self::report();
        foreach ([
            $report->markdown(),
            $report->sarif(),
            $report->sarif('doctor.toml', pretty: true),
            $report->codeQuality('doctor.toml'),
        ] as $written) {
            self::assertStringNotContainsString(self::SPECIMEN, $written);
        }
        self::assertStringContainsString('key: \\\\[REDACTED\\\\]', $report->sarif());
        self::assertStringContainsString('key: [REDACTED]', $report->codeQuality('doctor.toml'));
    }

    /** A text that is not UTF-8 is written as every rendering writes it, with U+FFFD for each piece. */
    public function testTextThatIsNotUtf8IsWrittenWithTheReplacementCharacter(): void
    {
        $broken = new Report("doc\xFFtor");
        $broken->push("a\xFF", 'A', Finding::fail("x\xC3", 'means', 'todo')->at(Location::inFile("f\xFF.toml")));
        $mended = new Report("doc\u{FFFD}tor");
        $mended->push(
            "a\u{FFFD}",
            'A',
            Finding::fail("x\u{FFFD}", 'means', 'todo')->at(Location::inFile("f\u{FFFD}.toml")),
        );
        self::assertSame($mended->markdown(), $broken->markdown());
        self::assertSame($mended->sarif(), $broken->sarif());
        self::assertSame($mended->codeQuality(), $broken->codeQuality());
        self::assertStringContainsString('"uri":"f%EF%BF%BD.toml"', $broken->sarif());
    }
}
