<?php

declare(strict_types=1);

namespace Lunarlight\Problem\Tests;

use Lunarlight\Backoff\Backoff;
use Lunarlight\Problem\Code;
use Lunarlight\Problem\Explain;
use Lunarlight\Problem\Plural;
use Lunarlight\Problem\Problem;
use Lunarlight\Problem\Repeated;
use Lunarlight\Problem\Retry;
use Lunarlight\Problem\Severity;
use Lunarlight\Problem\Unexplained;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ValueError;

final class ProblemTest extends TestCase
{
    public function testAProblemCarriesItsCodeAndItsThreeExplanations(): void
    {
        $problem = self::problem();
        self::assertEquals(self::shipped(), $problem->code);
        self::assertSame(
            ['Order 7 shipped this morning.', 'It can no longer be changed.', 'Return it when it arrives.'],
            [$problem->what, $problem->means, $problem->todo],
        );
        self::assertNull($problem->detail);
        self::assertSame(409, $problem->status());
        self::assertSame('ACME_E0001: Order 7 shipped this morning.', (string) $problem);
    }

    public function testAProblemIsAProblemDocumentWithoutItsDetail(): void
    {
        $problem = self::problem()->withDetail('carrier answered 200');
        self::assertSame('carrier answered 200', $problem->detail);
        self::assertSame(
            '{"type":"https://acme.example/errors#acme_e0001","title":"The order has already shipped","status":409,'
            . '"detail":"Order 7 shipped this morning.","code":"ACME_E0001","means":"It can no longer be changed.",'
            . '"todo":"Return it when it arrives.","severity":"error"}',
            json_encode($problem, JSON_UNESCAPED_SLASHES),
        );
    }

    public function testAProblemMattersAndExitsAsItsCodeIsDeclaredTo(): void
    {
        self::assertSame([Severity::Error, 1], [self::problem()->severity(), self::problem()->exit()]);
        $code = Code::declare('i', 'A', 400, 'T', 'D', severity: Severity::Critical, exit: 125);
        $problem = new Problem($code, 'W', 'M', 'T');
        self::assertSame([Severity::Critical, 125], [$problem->severity(), $problem->exit()]);
        self::assertSame('critical', $problem->jsonSerialize()['severity']);
        self::assertSame(
            ['advisory', 'warning', 'error', 'critical'],
            array_map(static fn(Severity $severity): string => $severity->value, Severity::cases()),
        );
        self::assertSame(Code::FAILURE, Code::declare('i', 'A', 400, 'T', 'D', exit: 1)->exit);
        foreach ([0, 126, 127, 130, 255, -1] as $exit) {
            self::assertFalse(Code::exitsWith($exit), (string) $exit);
            try {
                Code::declare('i', 'A', 400, 'T', 'D', exit: $exit);
                self::fail('it is declared');
            } catch (Unexplained $refused) {
                self::assertSame(
                    '"A" explains nothing; a code is letters, digits, - and _, its status is from 400 to 599,'
                        . ' its exit code from 1 to 125, and its title and docs are not blank',
                    $refused->getMessage(),
                );
            }
        }
        self::assertTrue(Code::exitsWith(1) && Code::exitsWith(125));
    }

    public function testAWaitIsSaidInWholeSecondsRoundedUp(): void
    {
        self::assertNull(self::problem()->retryAfter);
        self::assertArrayNotHasKey('retry_after', self::problem()->jsonSerialize());
        $waits = [
            0 => 0,
            1 => 1,
            999 => 1,
            1000 => 1,
            1001 => 2,
            30000 => 30,
            -1 => 0,
            PHP_INT_MAX => 9223372036854776,
        ];
        foreach ($waits as $milliseconds => $seconds) {
            $problem = self::problem()->withRetryAfter($milliseconds);
            self::assertSame($seconds, $problem->retryAfter, (string) $milliseconds);
            self::assertSame($seconds, $problem->jsonSerialize()['retry_after']);
        }
    }

    public function testAProblemPointsAtTheOneThatLedToItAndKeepsWhatItHad(): void
    {
        self::assertNull(self::problem()->cause);
        self::assertArrayNotHasKey('cause', self::problem()->jsonSerialize());
        $root = self::problem()->withRetryAfter(1500);
        $problem = self::problem()->withDetail('d')->causedBy($root)->withRetryAfter(1);
        self::assertSame($root, $problem->cause);
        self::assertSame($root->jsonSerialize(), $problem->jsonSerialize()['cause']);
        self::assertSame(['d', 1], [$problem->detail, $problem->retryAfter]);
        $detailed = $problem->withDetail('e');
        self::assertSame(['e', 1, $root], [$detailed->detail, $detailed->retryAfter, $detailed->cause]);
        self::assertSame(['d', 2], [$problem->detail, $root->retryAfter], 'what they were made from is as it was');
        self::assertNull($root->cause);
        // Each is a copy: the problem it was made from keeps its wait and its cause.
        $waited = $problem->withRetryAfter(5000);
        $led = $problem->causedBy($detailed);
        self::assertSame([5, $detailed], [$waited->retryAfter, $led->cause]);
        self::assertSame([1, $root], [$problem->retryAfter, $problem->cause]);
    }

    public function testTheSameProblemIsFoldedIntoTheFirstAndCounted(): void
    {
        self::assertSame([], Repeated::folded([]));
        $first = self::problem()->withDetail('first');
        $other = new Problem(self::shipped(), 'Order 8 shipped.', 'M', 'T');
        $elsewhere = new Problem(Code::declare('i', 'ACME_E0001', 409, 'T', 'D'), $first->what, 'M', 'T');
        $folded = Repeated::folded((static fn() => yield from [
            $first, $other, self::problem()->withDetail('second'), $elsewhere, self::problem(),
        ])());
        self::assertSame(
            [$first, $other, $elsewhere],
            array_map(static fn(Repeated $one): Problem => $one->problem, $folded),
        );
        self::assertSame([3, 1, 1], array_map(static fn(Repeated $one): int => $one->times, $folded));
        self::assertSame(
            ['this happened 3 times', null, null],
            array_map(static fn(Repeated $one): ?string => $one->said(), $folded),
        );
        self::assertSame('this happened 2 times', Repeated::folded([$first, $first])[0]->said());
    }

    public function testACredentialInAServiceMessageNeverReachesTheProblem(): void
    {
        $value = 'abc' . '123';
        $problem = self::problem()->withDetail("could not apply:\r\n  ACME_API_KEY: {$value}\n  retries: 3\n");
        self::assertSame("could not apply:\n  ACME_API_KEY: [REDACTED]\n  retries: 3", $problem->detail);
        self::assertSame(self::problem()->what, $problem->what, 'the detail is all that changes');
        self::assertNull(self::problem()->detail, 'the problem it was made from is as it was');
    }

    public function testACodeIsDeclaredOnlyWhereItExplainsItself(): void
    {
        $code = Code::declare('https://acme.example/errors', 'ABLE-1_x', 599, 'T', 'D', '2.0');
        self::assertSame(
            ['ABLE-1_x', 'https://acme.example/errors#able-1_x', 599, '2.0'],
            [$code->code, $code->type, $code->status, $code->retired],
        );
        self::assertSame('ABLE-1_x', (string) $code);
        self::assertSame(400, Code::declare('i', 'A', 400, 'T', 'D')->status);
        self::assertNull(Code::declare('i', 'A', 400, 'T', 'D')->retired);
        $unexplained = [
            ['', 400, 'T', 'D', '""'], ["A\n", 400, 'T', 'D', '"A\\n"'], ['A B', 400, 'T', 'D', '"A B"'],
            ['A/B', 400, 'T', 'D', '"A/B"'], ['É', 400, 'T', 'D', '"É"'], ["A\u{1}", 400, 'T', 'D', '"A\\u{1}"'],
            ["\xFF", 400, 'T', 'D', "\"\u{FFFD}\""], ['A', 399, 'T', 'D', '"A"'], ['A', 600, 'T', 'D', '"A"'],
            ['A', 400, " \t\n\f\r", 'D', '"A"'], ['A', 400, 'T', '  ', '"A"'],
        ];
        foreach ($unexplained as [$name, $status, $title, $docs, $quoted]) {
            self::assertFalse(Code::explained($name, $status, $title, $docs), $name . $status . $title . $docs);
            try {
                Code::declare('i', $name, $status, $title, $docs);
                self::fail('it is declared');
            } catch (Unexplained $refused) {
                self::assertSame(
                    $quoted . ' explains nothing; a code is letters, digits, - and _, its status is from 400 to 599,'
                        . ' its exit code from 1 to 125, and its title and docs are not blank',
                    $refused->getMessage(),
                );
            }
        }
        self::assertTrue(Code::explained('A', 400, "\v", "\u{A0}"), 'only the white space of ASCII is blank');
    }

    public function testAnErrorExplainsItselfUnderTheCallersCode(): void
    {
        $error = new class implements Explain {
            public function explain(Code $code): Problem
            {
                return new Problem($code, 'What.', 'Means.', 'Todo.');
            }
        };
        $code = self::shipped();
        self::assertSame($code, $error->explain($code)->code);
    }

    /** @return iterable<array{int, string}> */
    public static function counts(): iterable
    {
        yield [1, ''];
        yield [0, 's'];
        yield [2, 's'];
        yield [-1, 's'];
        yield [PHP_INT_MAX, 's'];
    }

    #[DataProvider('counts')]
    public function testOneIsSingularAndEverythingElseIsNot(int $count, string $suffix): void
    {
        self::assertSame($suffix, Plural::s($count));
    }

    public function testARetryWaitsTwiceAsLongEachTimeUntilItsAttemptsAreSpent(): void
    {
        $retry = new Retry();
        self::assertSame(
            [3, 200, Backoff::MOST, false],
            [$retry->attempts, $retry->backoff->first, $retry->backoff->longest, $retry->backoff->jitter],
        );
        self::assertSame([null, 200, 400, null, null], array_map($retry->again(...), [0, 1, 2, 3, -1]));
        $five = new Retry(5);
        self::assertSame([200, 400, 800, 1600, null], array_map($five->again(...), [1, 2, 3, 4, 5]));
        $spread = new Retry(4, new Backoff(1000, 60_000, true));
        self::assertSame([1000, 1500, 3000], [$spread->again(1), $spread->again(2, 32_768), $spread->again(3, 32_768)]);
        $longest = new Retry(PHP_INT_MAX);
        self::assertSame(Backoff::MOST, $longest->again(PHP_INT_MAX - 1), 'a wait too long to count is the longest');
        self::assertSame(Backoff::MOST, $longest->again(Backoff::MOST_FAILURES + 2));
        self::assertSame(200 << 30, $longest->again(31));
        $this->expectException(ValueError::class);
        $spread->again(2, 65_536);
    }

    public function testOnlyAFailureThatSurvivedItsRetriesIsSaidToPersist(): void
    {
        $retry = new Retry();
        self::assertSame(
            [null, null, 'still failing after 3 attempts', 'still failing after 4 attempts'],
            array_map($retry->said(...), [1, 2, 3, 4]),
        );
        self::assertSame(
            [null, 'still failing after 2 attempts'],
            array_map(new Retry(1)->said(...), [1, 2]),
            'one attempt is never persistence',
        );
        self::assertNull(new Retry(5)->said(4));
    }

    public static function shipped(): Code
    {
        return Code::declare(
            'https://acme.example/errors',
            'ACME_E0001',
            409,
            'The order has already shipped',
            'Return it instead.',
        );
    }

    private static function problem(): Problem
    {
        return new Problem(
            self::shipped(),
            'Order 7 shipped this morning.',
            'It can no longer be changed.',
            'Return it when it arrives.',
        );
    }
}
