<?php

declare(strict_types=1);

namespace Lunarlight\Problem\Tests;

use Lunarlight\Problem\Code;
use Lunarlight\Problem\Explain;
use Lunarlight\Problem\Plural;
use Lunarlight\Problem\Problem;
use Lunarlight\Problem\Retry;
use Lunarlight\Problem\Unexplained;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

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
            . '"todo":"Return it when it arrives."}',
            json_encode($problem, JSON_UNESCAPED_SLASHES),
        );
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
            ['', 400, 'T', 'D'], ["A\n", 400, 'T', 'D'], ['A B', 400, 'T', 'D'], ['A/B', 400, 'T', 'D'],
            ['É', 400, 'T', 'D'], ['A', 399, 'T', 'D'], ['A', 600, 'T', 'D'], ['A', 400, " \t\n\f\r", 'D'],
            ['A', 400, 'T', '  '],
        ];
        foreach ($unexplained as [$name, $status, $title, $docs]) {
            self::assertFalse(Code::explained($name, $status, $title, $docs), $name . $status . $title . $docs);
            try {
                Code::declare('i', $name, $status, $title, $docs);
                self::fail('it is declared');
            } catch (Unexplained $refused) {
                $quoted = json_encode($name, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES);
                self::assertStringStartsWith($quoted . ' explains nothing', $refused->getMessage());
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

    public function testARetryWaitsLongerEachTimeUntilItsAttemptsAreSpent(): void
    {
        $retry = new Retry();
        self::assertSame([3, 200], [$retry->attempts, $retry->wait]);
        self::assertSame([null, 200, 400, null, null], array_map($retry->again(...), [0, 1, 2, 3, -1]));
        $longest = new Retry(PHP_INT_MAX, PHP_INT_MAX)->again(2);
        self::assertSame(PHP_INT_MAX, $longest, 'a wait too long to count is the longest');
        self::assertSame(PHP_INT_MAX - 1, new Retry(PHP_INT_MAX, intdiv(PHP_INT_MAX, 2))->again(2));
        self::assertSame(PHP_INT_MAX, new Retry(PHP_INT_MAX, intdiv(PHP_INT_MAX, 2) + 1)->again(2));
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
