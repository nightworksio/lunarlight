<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Error;
use Lunarlight\Backoff\Backoff;
use Lunarlight\Problem\Code;
use Lunarlight\Problem\Problem;
use Lunarlight\Problem\Repeated;
use Lunarlight\Problem\Retry;
use Lunarlight\Problem\Severity;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use TypeError;
use ValueError;

/**
 * The classes of `Lunarlight\Problem\`, for what the vectors do not ask: what a code holds and is
 * refused for, that a code declared again is the one declared before, what a problem shows and
 * withholds, what a retry holds and refuses, and that only the extension makes a code or a count.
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
            [3, 200, 9_007_199_254_740_991, false],
            [$default->attempts, $default->backoff->first, $default->backoff->longest, $default->backoff->jitter],
        );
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
}
