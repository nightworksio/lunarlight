<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Error;
use LogicException;
use Lunarlight\Backoff\Backoff;
use Lunarlight\Problem\Came;
use Lunarlight\Problem\Code;
use Lunarlight\Problem\Explain;
use Lunarlight\Problem\Problem;
use Lunarlight\Problem\Remedy;
use Lunarlight\Problem\Repeated;
use Lunarlight\Problem\Retry;
use Lunarlight\Problem\Severity;
use Lunarlight\Problem\State;
use Lunarlight\Problem\Step;
use Lunarlight\Sse\Frame;
use Lunarlight\Sse\Limits;
use Lunarlight\Sse\Parser;
use Lunarlight\Sse\Reconnect;
use Lunarlight\Sse\SseError;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Throwable;
use TypeError;
use ValueError;

/**
 * The classes of `Lunarlight\Problem\`, for what the vectors do not ask: what a code holds and is
 * refused for, that a code declared again is the one declared before, what a problem shows and
 * withholds, what a retry holds and refuses, a code retired, an error that explains itself, and
 * that only the extension makes a code or a count.
 */
final class ProblemClassesTest extends TestCase
{
    private const string INDEX = 'https://acme.example/errors';

    public function testACodeHoldsWhatIsDeclaredOfIt(): void
    {
        $code = Code::declare('ACME_E0001', 409, 'Shipped', 'Return it instead.', self::INDEX);

        self::assertSame(
            ['ACME_E0001', 409, Severity::Error, Code::FAILURE, 'Shipped', 'Return it instead.', self::INDEX],
            [$code->code, $code->status, $code->severity, $code->exit, $code->title, $code->docs, $code->index],
        );
        self::assertSame(self::INDEX . '#acme_e0001', $code->uri());
        self::assertSame('ACME_E0001', (string) $code);
    }

    public function testACodeDeclaredAgainIsTheOneDeclaredBefore(): void
    {
        $first = Code::declare('ACME_E0002', 503, 'Closed', 'Wait.', self::INDEX, Severity::Critical, 3);
        $again = Code::declare('ACME_E0002', 503, 'Closed', 'Wait.', self::INDEX, Severity::Critical, 3);
        $other = Code::declare('ACME_E0002', 503, 'Closed', 'Wait.', self::INDEX, Severity::Warning, 3);

        self::assertSame([Severity::Critical, 3], [$first->severity, $first->exit]);
        self::assertEquals($first, $again);
        self::assertSame(Severity::Warning, $other->severity);
    }

    public function testAProcessThatDeclaresACodeOnEveryRequestKeepsItOnce(): void
    {
        // A title of a MiB, declared 256 times more, would hold 256 MiB more were each kept.
        $title = str_repeat('t', 1 << 20);
        $declare = static fn(): Code => Code::declare('ACME_E0009', 422, $title, 'Send another.', self::INDEX);
        $declare();
        $before = self::resident();
        for ($request = 0; $request < 256; $request++) {
            $declare();
        }

        self::assertLessThan(64 << 20, self::resident() - $before);
    }

    public function testARetiredCodeSaysWhenAndIsKeptBesideTheOneRaised(): void
    {
        $raised = Code::declare('ACME_E0005', 503, 'Closed', 'Wait.', self::INDEX, Severity::Warning, 3);
        $retired = $raised->retiredIn('2.0');

        self::assertSame([null, '2.0'], [$raised->retired, $retired->retired]);
        self::assertSame(
            ['ACME_E0005', 503, Severity::Warning, 3, 'Closed', 'Wait.', self::INDEX],
            [
                $retired->code,
                $retired->status,
                $retired->severity,
                $retired->exit,
                $retired->title,
                $retired->docs,
                $retired->index,
            ],
        );
        self::assertEquals($retired, $raised->retiredIn('2.0'));
        self::assertSame('3.0', $retired->retiredIn('3.0')->retired);
        $again = Code::declare('ACME_E0005', 503, 'Closed', 'Wait.', self::INDEX, Severity::Warning, 3);
        self::assertNull($again->retired);
    }

    public function testACodeIsRetiredInAVersionOrADate(): void
    {
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage('a code is retired in a version or a date, and a blank says neither');
        Code::declare('ACME_E0005', 503, 'Closed', 'Wait.', self::INDEX)->retiredIn(" \t");
    }

    public function testNothingRaisesARetiredCode(): void
    {
        $retired = Code::declare('ACME_E0006', 410, 'Gone', 'Use E0007.', self::INDEX)->retiredIn('2026-12-01');

        $this->expectException(ValueError::class);
        $this->expectExceptionMessage(
            'ACME_E0006 was retired in 2026-12-01, and nothing raises it; give the problem a code of its own',
        );
        new Problem($retired, 'w', 'm', 't');
    }

    public function testAnErrorOfAnApplicationExplainsItself(): void
    {
        $error = new class ('the ledger is locked') extends LogicException implements Explain {
            public function explain(Code $code): Problem
            {
                return new Problem($code, 'The ledger is locked.', 'Nothing was booked.', 'Unlock it.')
                    ->withDetail($this->getMessage());
            }
        };
        $explained = self::explained($error, Code::declare('ACME_E0008', 423, 'Locked', 'Unlock.', self::INDEX));

        self::assertSame(
            ['ACME_E0008', 'The ledger is locked.', 'the ledger is locked'],
            [$explained->code->code, $explained->what, $explained->detail()],
        );
    }

    /** @return array<string, array{Closure(): mixed, string, string}> */
    public static function sseRefusals(): array
    {
        $stopped = 'The events before that place were read, and nothing after it.';
        $larger = 'The event stream is larger in one place than this application reads.';
        $unsent = 'Nothing of the event was written.';
        $unwritten = 'The event cannot be written.';

        return [
            'a line too long' => [
                static fn(): array => new Parser(new Limits()->line(1))->feed("data: x\n"),
                $larger,
                $stopped,
            ],
            'an event too large' => [
                static fn(): array => new Parser(new Limits()->event(1))->feed("data: xy\n\n"),
                $larger,
                $stopped,
            ],
            'too much held' => [
                static fn(): array => new Parser(new Limits()->held(3))->feed("data: x\n"),
                $larger,
                $stopped,
            ],
            'an id with a line break' => [static fn(): Frame => new Frame()->id("a\nb"), $unwritten, $unsent],
            'an id with NUL' => [static fn(): Frame => new Frame()->id("a\0b"), $unwritten, $unsent],
            'an id no header carries' => [
                static fn(): Reconnect => Reconnect::resuming(' a'),
                'The stream cannot be resumed from the id kept.',
                'Nothing was asked of the server.',
            ],
            'a name with a line break' => [static fn(): Frame => new Frame()->name("a\rb"), $unwritten, $unsent],
            'a retry too long' => [
                static fn(): Frame => new Frame()->retry(Reconnect::MOST_RETRY + 1),
                $unwritten,
                $unsent,
            ],
        ];
    }

    /** @param Closure(): mixed $refused */
    #[DataProvider('sseRefusals')]
    public function testAnSseRefusalExplainsItselfAsItsCrateDoes(Closure $refused, string $what, string $means): void
    {
        $code = Code::declare('ACME_E0009', 502, 'No stream', 'Try another address.', self::INDEX);
        $error = null;
        try {
            $refused();
        } catch (SseError $thrown) {
            $error = $thrown;
        }
        self::assertInstanceOf(SseError::class, $error);
        $explained = self::explained($error, $code);

        self::assertSame(
            ['ACME_E0009', $what, $means, $error->getMessage()],
            [$explained->code->code, $explained->what, $explained->means, $explained->detail()],
        );
        self::assertNotSame('', $explained->todo);
    }

    /** `error`, explained as the problem `code`, through the interface alone. */
    private static function explained(Throwable&Explain $error, Code $code): Problem
    {
        return $error->explain($code);
    }

    /** @return array<string, array{Closure(): mixed}> */
    public static function unexplained(): array
    {
        return [
            'a code with a space' => [static fn(): Code => Code::declare('A B', 400, 't', 'd', self::INDEX)],
            'a status of success' => [static fn(): Code => Code::declare('A', 200, 't', 'd', self::INDEX)],
            'a status past 16 bits' => [static fn(): Code => Code::declare('A', 65_936, 't', 'd', self::INDEX)],
            'a blank title' => [static fn(): Code => Code::declare('A', 400, ' ', 'd', self::INDEX)],
            'a blank docs' => [static fn(): Code => Code::declare('A', 400, 't', '', self::INDEX)],
            'an exit of success' => [static fn(): Code => Code::declare('A', 400, 't', 'd', self::INDEX, null, 0)],
            'an exit past 8 bits' => [static fn(): Code => Code::declare('A', 400, 't', 'd', self::INDEX, null, 257)],
        ];
    }

    /** @param Closure(): mixed $declared */
    #[DataProvider('unexplained')]
    public function testACodeThatExplainsNothingIsAValueError(Closure $declared): void
    {
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage(
            'explains nothing; a code is letters, digits, - and _, its status is from 400 to 599, its exit code'
            . ' from 1 to 125, and its title and docs are not blank',
        );
        $declared();
    }

    public function testWhatExplainsACodeIsAskedOfAnyNumber(): void
    {
        self::assertSame(
            [true, false, false, true, false, false],
            [
                Code::explained('A', 404, 't', 'd'),
                Code::explained('A', 65_936, 't', 'd'),
                Code::explained('A', -1, 't', 'd'),
                Code::exitsWith(125),
                Code::exitsWith(126),
                Code::exitsWith(257),
            ],
        );
    }

    public function testAProblemShowsItsExplanationAndWithholdsItsDetail(): void
    {
        $code = Code::declare('ACME_E0003', 502, 'Upstream', 'It answered wrong.', self::INDEX, Severity::Warning, 4);
        $cause = new Problem($code, 'The name did not resolve.', 'm', 't');
        $problem = new Problem($code, 'The bank did not answer.', 'No payment is made.', 'Try later.')
            ->withDetail('token=ghp_' . 'abcdefghijklmnopqrstuvwxyz0123456789')
            ->withRetryAfter(1500)
            ->causedBy($cause);

        self::assertSame(
            ['The bank did not answer.', 'No payment is made.', 'Try later.', 2000, 502, Severity::Warning, 4],
            [
                $problem->what,
                $problem->means,
                $problem->todo,
                $problem->retryAfter,
                $problem->status,
                $problem->severity,
                $problem->exit,
            ],
        );
        self::assertSame('ACME_E0003', $problem->code->code);
        self::assertSame('The name did not resolve.', $problem->cause?->what);
        self::assertSame('token= [REDACTED]', $problem->detail());
        self::assertSame('ACME_E0003: The bank did not answer.', (string) $problem);
        self::assertStringNotContainsString('REDACTED', $problem->document());
    }

    public function testAnExtensionMemberIsWrittenAfterTheDocumentsOwnAsItWasGiven(): void
    {
        $code = Code::declare('ACME_E0005', 422, 'Unread', 'Send each field.', self::INDEX);
        $problem = new Problem($code, 'w', 'm', 't')
            ->withMember('errors', " [{\"pointer\" : \"/name\"}]\n")
            ->withRetryAfter(2000)
            ->withMember('cut', 'false');

        self::assertSame(['errors' => '[{"pointer" : "/name"}]', 'cut' => 'false'], $problem->members());
        self::assertStringEndsWith(
            '"severity":"error","retry_after":2,"errors":[{"pointer" : "/name"}],"cut":false}',
            $problem->document(),
        );
        self::assertSame([], new Problem($code, 'w', 'm', 't')->members());
        self::assertSame('ACME_E0005: w', (string) $problem);
    }

    public function testAProblemSaysWhereItStandsWhatElseToDoAndWhatEachStepCameTo(): void
    {
        $code = Code::declare('ACME_E0005', 422, 'Unread', 'Send each field.', self::INDEX);
        $plain = new Problem($code, 'w', 'm', 't');
        $problem = $plain
            ->inState(State::Guided)
            ->todoAt('/orders')
            ->orTry(new Remedy('Call us.'))
            ->withSteps([new Step('charge', Came::Done, lasting: true), new Step('mail', Came::Failed, 'late')])
            ->withDetail('d')
            ->markingDetail();

        self::assertSame([State::Actionable, State::Guided], [$plain->state, $problem->state]);
        self::assertSame(
            [['t', '/orders'], ['Call us.', null]],
            array_map(static fn(Remedy $one): array => [$one->action, $one->place], $problem->remedies()),
        );
        self::assertSame(
            [['charge', Came::Done, null, true], ['mail', Came::Failed, 'late', false]],
            array_map(
                static fn(Step $one): array => [$one->name, $one->came, $one->because, $one->lasting],
                $problem->steps(),
            ),
        );
        self::assertSame([false, true], [$plain->marksDetail(), $problem->marksDetail()]);
        self::assertSame([[], 1], [$plain->steps(), \count($plain->remedies())]);
        self::assertSame('token= [REDACTED]', new Remedy('a', 'token=ghp_' . str_repeat('a1', 18))->place);
    }

    public function testEachStateIsTheCratesOwn(): void
    {
        $code = Code::declare('ACME_E0005', 422, 'Unread', 'Send each field.', self::INDEX);
        foreach (State::cases() as $state) {
            self::assertSame($state, new Problem($code, 'w', 'm', 't')->inState($state)->state);
        }
        foreach (Came::cases() as $came) {
            self::assertSame($came, new Step('one', $came)->came);
        }
    }

    public function testAStepIsAStep(): void
    {
        $problem = new Problem(Code::declare('ACME_E0004', 400, 't', 'd', self::INDEX), 'w', 'm', 't');

        $this->expectException(TypeError::class);
        $this->expectExceptionMessage('a Step was expected');
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        $problem->withSteps(['mail']);
    }

    public function testACodeSaysWhatItMeansAndItsDocsWhereItDoesNot(): void
    {
        $code = Code::declare('ACME_E0010', 410, 'Gone', 'Look elsewhere.', self::INDEX);
        $meant = $code->meaning('It will not come back.');

        self::assertSame(['Look elsewhere.', 'It will not come back.'], [$code->means, $meant->means]);
        self::assertSame('It will not come back.', $meant->retiredIn('2.0')->means);
        self::assertSame('2.0', $code->retiredIn('2.0')->meaning('It is gone.')->retired);
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage('a code is declared to mean something, and a blank says nothing');
        $code->meaning(" \n");
    }

    /** @return iterable<string, array{string, string, string}> */
    public static function membersRefused(): iterable
    {
        yield 'name' => [
            '1st',
            '1',
            'the name of an extension member is not a letter and then letters, digits and `_`',
        ];
        yield 'reserved' => ['detail', '1', 'the name of an extension member is one the document writes itself'];
        yield 'repeated' => ['held', '1', 'the problem has an extension member of the name already'];
        yield 'too long' => ['a', str_repeat('[', 65_537), 'the value of an extension member is longer than one holds'];
        yield 'too deep' => ['a', str_repeat('[', 33), 'the value of an extension member nests deeper than one holds'];
        yield 'json' => ['a', '{', 'the value of an extension member is not one JSON value'];
        yield 'not UTF-8' => ['a', "\"\xff\"", 'the value of an extension member is not one JSON value'];
    }

    #[DataProvider('membersRefused')]
    public function testAMemberAProblemDoesNotTakeIsAValueError(string $name, string $value, string $said): void
    {
        $code = Code::declare('ACME_E0005', 422, 'Unread', 'Send each field.', self::INDEX);
        $problem = new Problem($code, 'w', 'm', 't')->withMember('held', '1');

        $this->expectException(ValueError::class);
        $this->expectExceptionMessage($said);
        $problem->withMember($name, $value);
    }

    public function testAProblemWithNothingBesideHasNothingBeside(): void
    {
        $problem = new Problem(Code::declare('ACME_E0004', 400, 't', 'd', self::INDEX), 'w', 'm', 't');

        self::assertSame([null, null, null], [$problem->retryAfter, $problem->cause, $problem->detail()]);
    }

    public function testAWaitBelowZeroIsAValueError(): void
    {
        $problem = new Problem(Code::declare('ACME_E0004', 400, 't', 'd', self::INDEX), 'w', 'm', 't');

        $this->expectException(ValueError::class);
        $this->expectExceptionMessage('a wait in milliseconds is a count from 0, not -1');
        $problem->withRetryAfter(-1);
    }

    public function testOnlyProblemsAreFolded(): void
    {
        $this->expectException(TypeError::class);
        $this->expectExceptionMessage('a Problem was expected');
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        Repeated::folded(['no problem']);
    }

    public function testARetryHoldsItsAttemptsAndItsBackoff(): void
    {
        $default = new Retry();
        $own = new Retry(5, new Backoff(100, 1000, true));

        self::assertSame(
            Tables::of('problem')['RETRY'] ?? null,
            [
                'attempts' => $default->attempts,
                'first_ms' => $default->backoff->first,
                'jitter' => $default->backoff->jitter,
                'longest_ms' => $default->backoff->longest,
            ],
        );
        self::assertSame(Tables::of('problem')['FAILURE'] ?? null, Code::FAILURE);
        self::assertSame(
            [5, 100, 1000, true],
            [$own->attempts, $own->backoff->first, $own->backoff->longest, $own->backoff->jitter],
        );
        self::assertSame([200, 400, null], [$default->again(1), $default->again(2), $default->again(3)]);
        self::assertSame('still failing after 3 attempts', $default->said(3));
        self::assertSame([null, 'still failing after 2 attempts'], [Retry::stillFailing(1), Retry::stillFailing(2)]);
    }

    /** @return array<string, array{Closure(): mixed, string}> */
    public static function miscounted(): array
    {
        return [
            'attempts below zero' => [
                static fn(): Retry => new Retry(-1),
                'the attempts is a count from 0 to 4294967295, not -1',
            ],
            'attempts past 32 bits' => [
                static fn(): Retry => new Retry(4_294_967_296),
                'the attempts is a count from 0 to 4294967295, not 4294967296',
            ],
            'an attempt below zero' => [
                static fn(): ?int => new Retry()->again(-1),
                'the attempts made is a count from 0 to 4294967295, not -1',
            ],
            'a draw past 16 bits' => [
                static fn(): ?int => new Retry()->again(1, 65_536),
                'a draw is a number from 0 to 65535, not 65536',
            ],
            'attempts said below zero' => [
                static fn(): ?string => new Retry()->said(-1),
                'the attempts made is a count from 0 to 4294967295, not -1',
            ],
            'attempts still failing below zero' => [
                static fn(): ?string => Retry::stillFailing(-1),
                'the attempts made is a count from 0 to 4294967295, not -1',
            ],
        ];
    }

    /** @param Closure(): mixed $counted */
    #[DataProvider('miscounted')]
    public function testACountOutOfRangeIsAValueError(Closure $counted, string $message): void
    {
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage($message);
        $counted();
    }

    public function testWhatOnlyTheExtensionMakesIsNotMadeElsewhere(): void
    {
        foreach ([Code::class, Repeated::class] as $class) {
            $scope = self::class;
            self::assertSame("Call to private {$class}::__construct() from scope {$scope}", self::made($class));
        }
    }

    /** What making an object of `class` from outside the extension throws, by its message. */
    private static function made(string $class): string
    {
        try {
            new $class();
        } catch (Error $refused) {
            return $refused->getMessage();
        }

        return 'made';
    }

    /** The bytes of memory the process holds, as `ps` reads them on Linux and macOS alike. */
    private static function resident(): int
    {
        $kibibytes = trim((string) shell_exec('ps -o rss= -p ' . getmypid()));
        self::assertMatchesRegularExpression('/^\d+$/', $kibibytes);

        return 1024 * (int) $kibibytes;
    }
}
