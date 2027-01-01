<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Doctor\Check;
use Lunarlight\Doctor\Evidence;
use Lunarlight\Doctor\ExitCodes;
use Lunarlight\Doctor\Location;
use Lunarlight\Doctor\Report;
use Lunarlight\Doctor\Status;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use stdClass;
use TypeError;
use ValueError;

/**
 * The extension's doctor classes beyond what the vectors ask: the parts of a check as PHP reads
 * them, the status and the exit code of a report, what is refused, and that neither a rendering nor
 * a dump shows a secret.
 */
final class DoctorClassesTest extends TestCase
{
    private const string PASSWORD = 'hunter2-' . 'not-a-real-password';

    public function testTheConstantsAreTheCrates(): void
    {
        $crate = Tables::of('doctor');
        self::assertSame($crate['STEP_SUMMARY'], Report::STEP_SUMMARY);
        self::assertSame($crate['STATUSES'], array_column(Status::cases(), 'value'));
        $codes = static fn(ExitCodes $codes): array => ['fail' => $codes->fail, 'warn' => $codes->warn];
        self::assertSame(
            $crate['EXIT_CODES'],
            ['FAILURES' => $codes(ExitCodes::failures()), 'GRADED' => $codes(ExitCodes::graded())],
        );
        $json = json_decode(new Report('doctor', [])->json(), true);
        self::assertIsArray($json);
        self::assertSame($crate['VERSION'], $json['version']);
    }

    public function testACheckSaysWhatItWasMadeOf(): void
    {
        $bare = new Check('cache.url', 'The cache', Status::Warn, 'What.');
        self::assertSame(
            ['cache.url', 'The cache', Status::Warn, 'What.', null, null, null, []],
            [$bare->id, $bare->title, $bare->status, $bare->what, $bare->means, $bare->todo, $bare->location,
                $bare->evidence()],
        );
        $check = new Check('cache.url', 'The cache', Status::Fail, 'What.', 'Means.', 'Todo.')
            ->at(new Location('old.toml'))
            ->at(new Location('app.toml', 9, 3))
            ->with(new Evidence('url', SecretText::of('redis://cache')))
            ->with(new Evidence('never held'));
        self::assertSame(['Means.', 'Todo.'], [$check->means, $check->todo]);
        self::assertSame(
            ['app.toml', 9, 3],
            [$check->location?->file, $check->location?->line, $check->location?->column],
        );
        [$url, $never] = $check->evidence();
        self::assertSame(['url', 'redis://cache'], [$url->name, $url->value()?->expose()]);
        self::assertSame(['never held', null], [$never->name, $never->value()]);
        $whole = new Location('app.toml');
        self::assertSame([null, null], [$whole->line, $whole->column]);
    }

    public function testTheStatusIsTheWorstAndTheExitCodeIts(): void
    {
        $checks = [];
        $codes = new ExitCodes(warn: 3, fail: 4);
        $seen = [[new Report('doctor', [])->status, new Report('doctor', [])->exitCode($codes)]];
        foreach ([Status::Skip, Status::Ok, Status::Warn, Status::Fail] as $status) {
            $checks[] = self::found($status);
            $report = new Report('doctor', $checks);
            $seen[] = [$report->status, $report->exitCode($codes)];
        }
        self::assertSame(
            [[Status::Skip, 0], [Status::Skip, 0], [Status::Ok, 0], [Status::Warn, 3], [Status::Fail, 4]],
            $seen,
        );
        self::assertSame(0, new Report('doctor', [self::found(Status::Warn)])->exitCode());
        self::assertSame(1, new Report('doctor', [self::found(Status::Fail)])->exitCode());
        self::assertSame(255, new ExitCodes(0, 255)->fail);
    }

    public function testNoRenderingAndNoDumpShowsASecret(): void
    {
        $password = new Secret(self::PASSWORD, 'CACHE_PASSWORD');
        $url = new SecretText(['redis://cache:', $password, '@cache.example:6379']);
        $check = new Check('cache.url', 'The cache', Status::Warn, 'It is reached without TLS.')
            ->with(new Evidence('cache.url', $url))
            ->with(new Evidence('password', $password));
        $report = new Report('acme doctor', [$check]);
        self::assertStringContainsString(
            'redis://cache:[REDACTED:CACHE_PASSWORD]@cache.example:6379',
            $report->text(),
        );
        $renderings = [
            $report->text(), $report->json(), $report->github(), $report->markdown(), $report->sarif(),
            $report->codeQuality(), $report->annotations('doctor.toml'),
        ];
        foreach ($renderings as $rendering) {
            self::assertStringNotContainsString(self::PASSWORD, $rendering);
        }
        self::assertSame(
            ['name' => 'cache.url', 'value' => 'redis://cache:[REDACTED:CACHE_PASSWORD]@cache.example:6379'],
            $check->evidence()[0]->__debugInfo(),
        );
        self::assertSame(['name' => 'never', 'value' => null], new Evidence('never')->__debugInfo());
    }

    public function testATextThatIsNoUtf8IsReportedAllTheSame(): void
    {
        $name = "caf\xe9.toml";
        $check = new Check($name, $name, Status::Fail, $name, $name, $name)
            ->at(new Location($name))
            ->with(new Evidence($name, $name));
        self::assertSame(9, substr_count(new Report($name, [$check])->json(), "caf\u{FFFD}.toml"));
    }

    public function testTheMessagesOfACheckAreWrittenAndWhatIsNoMessageRefused(): void
    {
        $said = '{"what":{"id":"acme.read","arguments":{"keys":7}}}';
        $check = new Check('a', 'A', Status::Ok, 'It reads.', said: $said);
        self::assertSame([$said, null], [$check->said, self::found(Status::Ok)->said]);
        self::assertStringContainsString('"said":' . $said, new Report('doctor', [$check])->json());
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage('what a check is said by is not its messages');
        new Report('doctor', [new Check('a', 'A', Status::Ok, 'It reads.', said: '{"todo":{}}')]);
    }

    public function testTheApplicationsOwnObjectIsKept(): void
    {
        $report = new Report('doctor', [], '{ "zone": "eu west" }');
        self::assertStringEndsWith(',"extension":{"zone":"eu west"}}', $report->json());
        self::assertStringNotContainsString('extension', new Report('doctor', [])->json());
    }

    /** @return array<string, array{class-string, non-empty-string, Closure(): mixed}> */
    public static function refused(): array
    {
        return [
            'a line below 0' => [
                ValueError::class,
                'a line is a count from 0, not -1',
                static fn(): mixed => new Location('app.toml', -1),
            ],
            'a column below 0' => [
                ValueError::class,
                'a column is a count from 0, not -2',
                static fn(): mixed => new Location('app.toml', 1, -2),
            ],
            'a code no process exits with' => [
                ValueError::class,
                'a process exits with 0 to 255, not 256',
                static fn(): mixed => new ExitCodes(0, 256),
            ],
            'a code for a warning below 0' => [
                ValueError::class,
                'a process exits with 0 to 255, not -1',
                static fn(): mixed => new ExitCodes(-1, 0),
            ],
            'a summary of less than nothing' => [
                ValueError::class,
                'the bytes of a summary is a count from 0, not -1',
                static fn(): mixed => new Report('doctor', [])->markdown(-1),
            ],
            'a value that is no text' => [
                TypeError::class,
                'a piece of a text is a string or a Secret',
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => new Evidence('key', new stdClass()),
            ],
            'a secret that is no text' => [
                ValueError::class,
                'a secret in a text is UTF-8',
                static fn(): mixed => new Evidence('key', new Secret("\xFF")),
            ],
            'a check that is none' => [
                TypeError::class,
                'a Check was expected',
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => new Report('doctor', [self::found(Status::Ok), 'a check']),
            ],
            'an extension that is a list' => [
                ValueError::class,
                'the extension is not one JSON object: ',
                static fn(): mixed => new Report('doctor', [], '["' . self::PASSWORD . '"]'),
            ],
            'an extension with a key twice' => [
                ValueError::class,
                'the extension is not one JSON object: ',
                static fn(): mixed => new Report(
                    'doctor',
                    [],
                    '{"' . self::PASSWORD . '":1,"' . self::PASSWORD . '":2}',
                ),
            ],
        ];
    }

    /**
     * @param class-string $class
     * @param non-empty-string $said
     * @param Closure(): mixed $call
     */
    #[DataProvider('refused')]
    public function testWhatIsNoneIsRefusedAndQuotedByNoMessage(string $class, string $said, Closure $call): void
    {
        $refused = Printing::thrown($call);
        self::assertSame($class, $refused::class);
        self::assertStringStartsWith($said, $refused->getMessage());
        self::assertStringNotContainsString(self::PASSWORD, $refused->getMessage());
    }

    /** A check that came out as `status`. */
    private static function found(Status $status): Check
    {
        return new Check($status->value, $status->name, $status, 'What.', 'Means.', 'Todo.');
    }
}
