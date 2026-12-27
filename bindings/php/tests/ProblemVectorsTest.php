<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Backoff\Backoff;
use Lunarlight\Problem\Came;
use Lunarlight\Problem\Code;
use Lunarlight\Problem\Problem;
use Lunarlight\Problem\Remedy;
use Lunarlight\Problem\Repeated;
use Lunarlight\Problem\Retry;
use Lunarlight\Problem\Severity;
use Lunarlight\Problem\State;
use Lunarlight\Problem\Step;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;
use RuntimeException;
use ValueError;

/**
 * Every vector under `vectors/problem/`, answered by the extension's classes as the crate's own
 * runner answers it. A case's kind is told by its directories, `document/`, `folded/`,
 * `declared/` and `retry/`; the shapes are written at the head of
 * `crates/lunarlight-problem/tests/vectors.rs`.
 */
final class ProblemVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'problem';

    /** The extension's problem takes texts, and says no message. */
    protected const array PASSED_OVER = ['told/'];

    protected function answer(Input $input): array
    {
        $case = (string) $this->dataName();

        return match (true) {
            str_starts_with($case, 'document/') => self::documented($input),
            str_starts_with($case, 'folded/') => ['ok' => self::folded($input)],
            str_starts_with($case, 'declared/') => ['ok' => self::declared($input)],
            str_starts_with($case, 'retry/') => self::retried($input),
            default => throw new RuntimeException("no kind of case {$case}"),
        };
    }

    /**
     * What an extension member is refused with, in the crate's words, and the kind a vector names
     * the refusal by.
     */
    private const array REFUSED = [
        'the name of an extension member is not a letter and then letters, digits and `_`' => 'name',
        'the name of an extension member is one the document writes itself' => 'reserved',
        'the problem has an extension member of the name already' => 'repeated',
        'the problem has as many extension members as it holds' => 'too_many',
        'the value of an extension member is longer than one holds' => 'too_long',
        'the value of an extension member nests deeper than one holds' => 'too_deep',
        'the value of an extension member is not one JSON value' => 'json',
    ];

    /**
     * The document of the problem a vector writes, or the kind of the refusal of a member it does
     * not take.
     *
     * @return array<string, mixed>
     */
    private static function documented(Input $input): array
    {
        try {
            return ['ok' => self::document(self::problem($input->object('problem')))];
        } catch (ValueError $refused) {
            $kind = self::REFUSED[$refused->getMessage()] ?? throw $refused;

            return ['error' => $kind];
        }
    }

    /**
     * The problem's document, read back as JSON, the same document as its text, and its exit code.
     *
     * @return array<string, mixed>
     */
    private static function document(Problem $problem): array
    {
        $text = $problem->document();

        return [
            'document' => json_decode($text, flags: JSON_THROW_ON_ERROR),
            'text' => $text,
            'exit' => $problem->exit,
        ];
    }

    /** @return list<array<string, mixed>> */
    private static function folded(Input $input): array
    {
        $problems = array_map(self::problem(...), $input->objects('problems'));

        return array_map(
            static fn(Repeated $one): array => [
                'code' => $one->problem->code->code,
                'what' => $one->problem->what,
                'times' => $one->times,
                'said' => $one->said,
            ],
            Repeated::folded($problems),
        );
    }

    /** Whether what is declared explains the code and its exit code is a failure's. */
    private static function declared(Input $input): bool
    {
        $code = $input->text('code');
        $status = $input->number('status');
        $title = $input->text('title');
        $docs = $input->text('docs');
        $input->maybe('severity');
        $exit = $input->has('exit') ? $input->number('exit') : Code::FAILURE;

        $means = $input->maybe('means');
        $explains = Code::explained($code, $status, $title, $docs) && Code::exitsWith($exit);
        if (!$explains || $means === null) {
            return $explains;
        }
        try {
            Code::declare($code, $status, $title, $docs, 'https://acme.example/errors')->meaning($means);
        } catch (ValueError) {
            return false;
        }

        return true;
    }

    /** @return array<string, mixed> */
    private static function retried(Input $input): array
    {
        $tries = $input->object('retry');
        $backoff = null;
        if ($tries->has('backoff')) {
            $waits = $tries->object('backoff');
            $jitter = $waits->any('jitter') === true;
            $backoff = new Backoff($waits->number('first_ms'), $waits->number('longest_ms'), $jitter);
        }
        $retry = new Retry($tries->number('attempts'), $backoff);
        $attempt = $input->number('attempt');
        $draw = $input->any('draw');
        if ($draw !== null && !\is_int($draw)) {
            throw new RuntimeException('a draw is a number or null');
        }
        try {
            $wait = $retry->again($attempt, $draw);
        } catch (ValueError) {
            return ['error' => 'out_of_range'];
        }

        return ['ok' => ['wait_ms' => $wait, 'said' => $retry->said($attempt)]];
    }

    /** A problem as a vector writes one. */
    private static function problem(Input $written): Problem
    {
        $declared = $written->object('declared');
        $severity = $declared->maybe('severity');
        $code = Code::declare(
            $declared->text('code'),
            $declared->number('status'),
            $declared->text('title'),
            $declared->text('docs'),
            $declared->text('index'),
            $severity === null ? null : Severity::from($severity),
            $declared->has('exit') ? $declared->number('exit') : Code::FAILURE,
        );
        $means = $declared->maybe('means');
        $code = $means === null ? $code : $code->meaning($means);
        $problem = new Problem($code, $written->text('what'), $written->text('means'), $written->text('todo'));
        $detail = $written->maybe('detail');
        $problem = $detail === null ? $problem : $problem->withDetail($detail);
        $wait = $written->any('retry_after_ms');
        $problem = \is_int($wait) ? $problem->withRetryAfter($wait) : $problem;

        $state = $written->maybe('state');
        $problem = $state === null ? $problem : $problem->inState(State::from($state));
        $place = $written->maybe('todo_at');
        $problem = $place === null ? $problem : $problem->todoAt($place);
        foreach ($written->objects('remedies') as $remedy) {
            $problem = $problem->orTry(new Remedy($remedy->text('action'), $remedy->maybe('place')));
        }
        $steps = [];
        foreach ($written->objects('steps') as $step) {
            $came = Came::from($step->text('came'));
            $steps[] = new Step($step->text('name'), $came, $step->maybe('because'), $step->any('lasting') === true);
        }
        $problem = $problem->withSteps($steps);
        if ($written->any('marking_detail') === true) {
            $problem = $problem->markingDetail();
        }

        if ($written->has('cause')) {
            $problem = $problem->causedBy(self::problem($written->object('cause')));
        }
        foreach ($written->list('members') as $member) {
            if (!\is_array($member) || !\is_string($member[0] ?? null) || !\is_string($member[1] ?? null)) {
                throw new RuntimeException('a member is its name and its value, each a text');
            }
            $problem = $problem->withMember($member[0], $member[1]);
        }

        return $problem;
    }
}
