<?php

declare(strict_types=1);

namespace Lunarlight\Problem\Tests;

use Lunarlight\Backoff\Backoff;
use Lunarlight\Problem\Code;
use Lunarlight\Problem\Problem;
use Lunarlight\Problem\Repeated;
use Lunarlight\Problem\Retry;
use Lunarlight\Problem\Severity;
use Lunarlight\Problem\Unexplained;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;
use ValueError;

/**
 * A problem is written as what is declared about its code, `what`, `means` and `todo`, and
 * where it has them its `detail`, its wait as `retry_after_ms` and its `cause`, a problem
 * written the same way. A retry is `{ "attempts" }`, with its `backoff` where it is not the default,
 * asked for its wait and its sentence after `attempt` attempts, the wait spread by `draw`.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'problem';

    protected function answer(Input $input): array
    {
        if ($input->has('problem')) {
            $problem = self::problem($input->object('problem'));

            return ['ok' => ['document' => $problem, 'exit' => $problem->exit()]];
        }
        if ($input->has('problems')) {
            $folded = Repeated::folded(array_map(self::problem(...), $input->objects('problems')));

            return ['ok' => array_map(static fn(Repeated $one): array => [
                'code' => $one->problem->code->code,
                'what' => $one->problem->what,
                'times' => $one->times,
                'said' => $one->said(),
            ], $folded)];
        }

        if ($input->has('retry')) {
            return self::retried($input);
        }

        return ['ok' => self::declares($input)];
    }

    /**
     * The wait a retry asks for after `attempt` attempts and how the failure then reads, or the
     * refusal of a draw outside 16 bits.
     *
     * @return array<string, mixed>
     */
    private static function retried(Input $input): array
    {
        $tries = $input->object('retry');
        $backoff = null;
        if ($tries->has('backoff')) {
            $waits = $tries->object('backoff');
            $backoff = new Backoff(
                $waits->number('first_ms'),
                $waits->number('longest_ms'),
                $waits->any('jitter') === true,
            );
        }
        $retry = new Retry($tries->number('attempts'), $backoff);
        $attempt = $input->number('attempt');
        $draw = $input->any('draw');
        self::assertTrue($draw === null || \is_int($draw));
        try {
            $wait = $retry->again($attempt, $draw);
        } catch (ValueError) {
            return ['error' => 'out_of_range'];
        }

        return ['ok' => ['wait_ms' => $wait, 'said' => $retry->said($attempt)]];
    }

    /** Whether what is declared explains the code, by asking and by declaring it. */
    private static function declares(Input $declared): bool
    {
        $code = $declared->text('code');
        $status = $declared->number('status');
        $title = $declared->text('title');
        $docs = $declared->text('docs');
        $severity = Severity::from($declared->maybe('severity') ?? 'error');
        $exit = $declared->has('exit') ? $declared->number('exit') : Code::FAILURE;
        $explains = Code::explained($code, $status, $title, $docs) && Code::exitsWith($exit);
        try {
            Code::declare('https://acme.example/errors', $code, $status, $title, $docs, null, $severity, $exit);
            self::assertTrue($explains, 'it is declared');
        } catch (Unexplained) {
            self::assertFalse($explains, 'it is not declared');
        }

        return $explains;
    }

    private static function problem(Input $written): Problem
    {
        $declared = $written->object('declared');
        $problem = new Problem(
            Code::declare(
                $declared->text('index'),
                $declared->text('code'),
                $declared->number('status'),
                $declared->text('title'),
                $declared->text('docs'),
                severity: Severity::from($declared->maybe('severity') ?? 'error'),
                exit: $declared->has('exit') ? $declared->number('exit') : Code::FAILURE,
            ),
            $written->text('what'),
            $written->text('means'),
            $written->text('todo'),
        );
        if ($written->has('detail')) {
            $problem = $problem->withDetail($written->text('detail'));
        }
        if ($written->has('retry_after_ms')) {
            $problem = $problem->withRetryAfter($written->number('retry_after_ms'));
        }

        return $written->has('cause') ? $problem->causedBy(self::problem($written->object('cause'))) : $problem;
    }
}
