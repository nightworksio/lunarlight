<?php

declare(strict_types=1);

namespace Lunarlight\Doctor\Tests;

use LogicException;
use Lunarlight\Doctor\Check;
use Lunarlight\Doctor\Evidence;
use Lunarlight\Doctor\ExitCodes;
use Lunarlight\Doctor\Finding;
use Lunarlight\Doctor\Location;
use Lunarlight\Doctor\Report;
use Lunarlight\Doctor\Secret;
use Lunarlight\Doctor\SecretText;
use Lunarlight\Doctor\Status;
use PHPUnit\Framework\TestCase;
use RuntimeException;
use Stringable;

/** What the vectors do not ask: the API around the renderings. */
final class ReportTest extends TestCase
{
    public function testTheWorstStatusSpeaksForAReport(): void
    {
        self::assertSame([Status::Fail, Status::Warn, Status::Ok, Status::Skip], Status::all());
        foreach (Status::all() as $one) {
            foreach (Status::all() as $other) {
                $rank = static fn(Status $status): int|false => array_search($status, Status::all(), true);
                $worst = $rank($one) <= $rank($other) ? $one : $other;
                self::assertSame($worst, $one->worst($other), "{$one->value} {$other->value}");
            }
        }
    }

    public function testALocationHasALineOnlyFromOneAndAColumnOnlyWithItsLine(): void
    {
        self::assertSame('app.toml', (string) Location::inFile('app.toml'));
        self::assertSame('app.toml:3', (string) Location::atLine('app.toml', 3));
        self::assertSame('app.toml:1', (string) Location::atLine('app.toml', 1));
        self::assertSame('app.toml', (string) Location::atLine('app.toml', 0));
        self::assertSame('app.toml:1:1', (string) Location::atColumn('app.toml', 1, 1));
        self::assertSame('app.toml', (string) Location::atColumn('app.toml', 0, 7));
        self::assertSame('app.toml', (string) Location::atColumn('app.toml', -1, 7));
        self::assertSame('app.toml:3', (string) Location::atColumn('app.toml', 3, 0));
        self::assertSame('app.toml:3', (string) Location::atColumn('app.toml', 3, -2));
        self::assertSame(['file' => 'a', 'line' => 3, 'column' => null], Location::atLine('a', 3)->jsonSerialize());
    }

    public function testASecretIsShownAsItsRedactionWhereverAValueWouldBe(): void
    {
        $secret = Secret::named('API_TOKEN', 'hunter2');
        self::assertSame(
            ['hunter2', '[REDACTED:API_TOKEN]', '"[REDACTED:API_TOKEN]"'],
            [$secret->expose(), (string) $secret, json_encode($secret)],
        );
        self::assertSame('[REDACTED]', (string) Secret::of('hunter2'));
        self::assertNull(Secret::of('hunter2')->name);
        self::assertSame(['name' => 'API_TOKEN', 'value' => '[REDACTED:API_TOKEN]'], $secret->__debugInfo());
        self::assertSame(['name' => null, 'value' => '[REDACTED]'], Secret::of('hunter2')->__debugInfo());
        $text = SecretText::of('redis://cache:')->thenSecret($secret);
        foreach ([$secret, $text, Evidence::shown('a', $text)] as $holder) {
            ob_start();
            var_dump($holder);
            $dumped = (string) ob_get_clean() . print_r($holder, true) . var_export($holder, true)
                . var_export((array) $holder, true) . json_encode($holder);
            self::assertStringNotContainsString('hunter2', $dumped);
        }
        $this->expectException(LogicException::class);
        serialize($secret);
    }

    public function testATraceThroughASecretDoesNotShowIt(): void
    {
        $ignored = (string) ini_get('zend.exception_ignore_args');
        ini_set('zend.exception_ignore_args', '0');
        try {
            (static function (Secret $secret, SecretText $text): never {
                throw new RuntimeException("failed with {$secret} in {$text}");
            })(Secret::of('hunter2'), SecretText::empty()->thenSecret(Secret::named('A', 'hunter2')));
        } catch (RuntimeException $thrown) {
            $arguments = $thrown->getTrace()[0]['args'] ?? null;
            self::assertInstanceOf(Secret::class, $arguments[0] ?? null, 'the trace holds the arguments');
            $shown = (string) $thrown . $thrown->getTraceAsString() . print_r($arguments, true)
                . var_export($arguments, true);
            self::assertStringNotContainsString('hunter2', $shown);
        } finally {
            ini_set('zend.exception_ignore_args', $ignored);
        }
    }

    public function testASecretIsNotSerialisedInsideAText(): void
    {
        $this->expectException(LogicException::class);
        serialize(SecretText::of(Secret::of('hunter2')));
    }

    public function testATextKeepsItsSecretsApartFromItsPlainText(): void
    {
        $secret = Secret::of('hunter2');
        $text = SecretText::of('redis://cache:')->thenSecret($secret)->then('@cache');
        self::assertSame('redis://cache:[REDACTED]@cache', (string) $text);
        self::assertSame('"redis://cache:[REDACTED]@cache"', json_encode($text, JSON_UNESCAPED_SLASHES));
        self::assertSame(['redis://cache:', $secret, '@cache'], $text->segments());
        self::assertSame($text, SecretText::of($text));
        self::assertSame([$secret], SecretText::of($secret)->segments());
        self::assertSame([], SecretText::empty()->segments());
    }

    public function testEvidenceIsWithheldWholeOnlyWhereNothingOfItIsPlain(): void
    {
        $secret = Secret::of('hunter2');
        self::assertTrue(Evidence::withheld('a')->isWithheld());
        self::assertSame('[REDACTED]', Evidence::withheld('a')->printed());
        self::assertTrue(Evidence::shown('a', $secret)->isWithheld());
        self::assertTrue(Evidence::shown('a', SecretText::of('')->thenSecret($secret))->isWithheld());
        self::assertFalse(Evidence::shown('a', SecretText::of(' ')->thenSecret($secret))->isWithheld());
        self::assertFalse(Evidence::shown('a', '')->isWithheld(), 'an empty value is a value');
        self::assertSame(['name' => 'a', 'value' => ''], Evidence::shown('a', '')->jsonSerialize());
        self::assertSame(['name' => 'a', 'value' => null], Evidence::shown('a', $secret)->jsonSerialize());
    }

    public function testAValueIsDisplayedAsItIsWrittenAsText(): void
    {
        $shown = new class implements Stringable {
            public function __toString(): string
            {
                return 'shown';
            }
        };
        $printed = array_map(
            static fn(Stringable|int|float|bool $value): string => Evidence::displayed('a', $value)->printed(),
            [3, 1.5, true, false, $shown, Secret::named('A', 'hunter2')],
        );
        self::assertSame(['3', '1.5', 'true', 'false', 'shown', '[REDACTED:A]'], $printed);
    }

    public function testAFindingIsMadeOneStepAtATimeAndEachStepIsANewFinding(): void
    {
        $ok = Finding::ok('It holds.');
        $more = $ok->withMeans('Means.')->withTodo('Todo.')->at(Location::inFile('a'))
            ->shown('a', 'b')->displayed('c', 1)->withheld('d');
        self::assertSame(
            [Status::Ok, 'It holds.', null, null, null, []],
            [$ok->status, $ok->what, $ok->means, $ok->todo, $ok->location, $ok->evidence],
        );
        self::assertSame(['Means.', 'Todo.', 'a'], [$more->means, $more->todo, $more->location?->file]);
        $seen = static fn(Evidence $seen): string => "{$seen->name}: {$seen->printed()}";
        self::assertSame(['a: b', 'c: 1', 'd: [REDACTED]'], array_map($seen, $more->evidence));
        foreach ([
            static fn(Finding $finding): Finding => $finding->withMeans('Means.'),
            static fn(Finding $finding): Finding => $finding->withTodo('Todo.'),
            static fn(Finding $finding): Finding => $finding->at(Location::inFile('a')),
            static fn(Finding $finding): Finding => $finding->shown('a', 'b'),
        ] as $step) {
            $kept = Finding::ok('It holds.');
            self::assertNotSame($kept, $step($kept));
            self::assertEquals(Finding::ok('It holds.'), $kept, 'a step leaves the finding it was taken from');
        }
        $warn = Finding::warn('What.', 'Means.', 'Todo.');
        self::assertSame([Status::Warn, 'Means.', 'Todo.'], [$warn->status, $warn->means, $warn->todo]);
        $fail = Finding::fail('What.', 'Means.', 'Todo.');
        self::assertSame([Status::Fail, 'Means.', 'Todo.'], [$fail->status, $fail->means, $fail->todo]);
        self::assertSame([Status::Skip, null], [Finding::skip('Why.')->status, Finding::skip('Why.')->means]);
    }

    public function testChecksRunInTheirOrderAndTheReportCountsThem(): void
    {
        $checks = [
            self::check('a', Finding::ok('A.')),
            self::check('b', Finding::warn('B.', 'M.', 'T.')),
            self::check('c', Finding::skip('C.')),
        ];
        $report = Report::run('acme doctor', $checks);
        self::assertSame(['a', 'b', 'c'], array_map(static fn($checked): string => $checked->id, $report->checks()));
        self::assertSame('The a', $report->checks()[0]->title);
        self::assertSame(
            [Status::Warn, 0, 1, 1, 1],
            [$report->status(), ...array_map($report->count(...), Status::all())],
        );
        self::assertSame([0, 1], [$report->exitCode(ExitCodes::failures()), $report->exitCode(ExitCodes::graded())]);
        $report->push('d', 'The d', Finding::fail('D.', 'M.', 'T.'));
        self::assertSame(
            [Status::Fail, 1, 2],
            [$report->status(), $report->exitCode(ExitCodes::failures()), $report->exitCode(ExitCodes::graded())],
        );
        $empty = new Report('acme doctor');
        self::assertSame([Status::Skip, 0], [$empty->status(), $empty->exitCode(ExitCodes::graded())]);
        $empty->push('a', 'A', Finding::ok('A.'));
        self::assertSame([Status::Ok, 0], [$empty->status(), $empty->exitCode(new ExitCodes(5, 6))]);
        self::assertSame([5, 6], [new ExitCodes(5, 6)->warn, new ExitCodes(5, 6)->fail]);
    }

    public function testTheJsonIsOneLineOrIndentedByTwo(): void
    {
        $report = new Report('acme doctor');
        $report->push('a', 'A', Finding::ok('A.')->at(Location::atLine('app.toml', 9)));
        self::assertStringStartsWith('{"version":' . Report::VERSION . ',', $report->json());
        self::assertStringNotContainsString("\n", $report->json());
        $pretty = <<<'JSON'
            {
              "version": 1,
              "name": "acme doctor",
              "status": "ok",
              "checks": [
                {
                  "id": "a",
                  "title": "A",
                  "status": "ok",
                  "what": "A.",
                  "means": null,
                  "todo": null,
                  "location": {
                    "file": "app.toml",
                    "line": 9,
                    "column": null
                  },
                  "evidence": []
                }
              ]
            }
            JSON;
        self::assertSame($pretty, $report->json(true));
        self::assertSame($report->json(), json_encode($report, JSON_UNESCAPED_SLASHES));
        $report->push('<b>', "a\rb", Finding::ok("\u{2028}"));
        self::assertStringContainsString(
            "\"id\":\"<b>\",\"title\":\"a\\rb\",\"status\":\"ok\",\"what\":\"\u{2028}\"",
            $report->json(),
        );
        self::assertStringContainsString("[ok]   <b>: a\\rb\n  what:  \\u{2028}\n", $report->text());
    }

    public function testTextThatIsNotUtf8IsReadAsWellAsItCanBe(): void
    {
        $report = new Report("doctor \xFF");
        $report->push(
            "\xE1\x80",
            'T,:',
            Finding::skip("\xF0\x90\x80\t\0\u{7f}\u{9f}\u{1F469}")->at(Location::inFile('a,b:c%')),
        );
        self::assertSame(
            "[skip] \u{FFFD}: T,:\n  what:  \u{FFFD}\\t\\u{0}\\u{7f}\\u{9f}\u{1F469}\n  at:    a,b:c%\n"
                . "[skip] doctor \u{FFFD}: 0 failed, 0 warned, 0 ok, 1 skipped\n",
            $report->text(),
        );
        self::assertSame(
            "::notice title=doctor \u{FFFD}%3A T%2C%3A,file=a%2Cb%3Ac%25::\u{FFFD}\t\0\u{7f}\u{9f}\u{1F469}\n",
            $report->github(),
        );
        self::assertStringContainsString("\"name\":\"doctor \u{FFFD}\"", $report->json());
    }

    private static function check(string $id, Finding $finding): Check
    {
        return new readonly class ($id, $finding) implements Check {
            public function __construct(private string $id, private Finding $finding) {}

            public function id(): string
            {
                return $this->id;
            }

            public function title(): string
            {
                return "The {$this->id}";
            }

            public function run(): Finding
            {
                return $this->finding;
            }
        };
    }
}
