<?php

declare(strict_types=1);

namespace Lunarlight\Forge\Tests;

use Lunarlight\Forge\Api;
use Lunarlight\Forge\Check;
use Lunarlight\Forge\CheckState;
use Lunarlight\Forge\Forge;
use Lunarlight\Forge\ForgeError;
use Lunarlight\Forge\Kept;
use Lunarlight\Forge\Kind;
use Lunarlight\Forge\Listed;
use Lunarlight\Forge\On;
use Lunarlight\Forge\Required;
use Lunarlight\Http\Response;
use PHPUnit\Framework\TestCase;

final class ChecksTest extends TestCase
{
    public function testEachForgeSStatusIsReadIntoOneState(): void
    {
        foreach ([
            [Forge::GitHub, 'success', false, CheckState::Passed],
            [Forge::GitHub, 'failure', false, CheckState::Failed],
            [Forge::GitHub, 'error', false, CheckState::Failed],
            [Forge::GitHub, 'pending', false, CheckState::Pending],
            [Forge::GitHub, 'skipped', false, CheckState::Pending],
            [Forge::GitHub, 'warning', false, CheckState::Pending],
            [Forge::Forgejo, 'warning', false, CheckState::Passed],
            [Forge::Forgejo, 'failed', false, CheckState::Pending],
            [Forge::GitLab, 'skipped', false, CheckState::Passed],
            [Forge::GitLab, 'failed', true, CheckState::Failed],
            [Forge::GitLab, 'canceled', false, CheckState::Failed],
            [Forge::GitLab, 'manual', false, CheckState::Pending],
            [Forge::GitLab, 'manual', true, CheckState::Passed],
            [Forge::GitLab, 'failure', false, CheckState::Failed],
            [Forge::GitLab, 'warning', false, CheckState::Pending],
        ] as [$forge, $said, $allowed, $state]) {
            $body = $forge === Forge::GitLab
                ? json_encode([['name' => 'x', 'status' => $said, 'allow_failure' => $allowed]], JSON_THROW_ON_ERROR)
                : json_encode(['statuses' => [['context' => 'x', 'state' => $said]]], JSON_THROW_ON_ERROR);
            [[$check]] = Check::statuses($forge, $body);
            self::assertSame($state, $check->state(), "{$forge->value} {$said}");
            self::assertSame($allowed, $check->allowedToFail());
        }
        $forgejo = Check::statuses(Forge::Forgejo, '{"statuses":[{"context":"x","status":"success"}]}')[0][0];
        self::assertSame(['success', CheckState::Passed], [$forgejo->said(), $forgejo->state()]);
        $unread = ['{"statuses":[{"context":"x","state":"a","status":"b"}]}', '{"statuses":[{"context":"x"}]}'];
        foreach ($unread as $body) {
            try {
                Check::statuses(Forge::GitHub, $body);
                self::fail($body);
            } catch (ForgeError $error) {
                self::assertSame(Kind::Malformed, $error->reason());
            }
        }
        self::assertSame(['pending', 'passed', 'failed'], array_column(CheckState::cases(), 'value'));
    }

    public function testEveryFlowIsRunWithAnyClient(): void
    {
        $answers = ['{"check_runs":[{"name":"a","status":"completed","conclusion":"skipped"}]}', '{"statuses":[]}'];
        $checks = Api::github()->repository('a/b')->checks('main')->run(
            static function () use (&$answers): Response {
                return new Response(200, [], array_shift($answers));
            },
        );
        self::assertInstanceOf(Listed::class, $checks);
        self::assertSame(CheckState::Passed, $checks->items()[0]->state());
        $required = Api::codeberg()->repository('a/b')->requiredChecks('main')->run(
            static fn(): Response => new Response(
                200,
                [],
                '{"enable_status_check":true,"status_check_contexts":["c"]}',
            ),
        );
        self::assertInstanceOf(Required::class, $required);
        self::assertSame(['c'], $required->checks());
        $answers = ['[]', '{"id":1,"body":"t","created_at":"2026-01-01T00:00:00Z"}'];
        $kept = Api::gitlab()->repository('a/b')->keepComment(On::issue(1), 'bot', 'r', 't')->run(
            static function () use (&$answers): Response {
                return new Response(200, [], array_shift($answers));
            },
        );
        self::assertInstanceOf(Kept::class, $kept);
        self::assertSame([Kept::MADE, 1], [$kept->name(), $kept->comment()->id()]);
    }

    public function testManyRequiredChecksAreReadInTimeLinearInTheirCount(): void
    {
        $names = implode(',', array_map(static fn(int $n): string => "\"c{$n}\"", range(0, 49_999)));
        $body = "{\"enable_status_check\":true,\"status_check_contexts\":[{$names},{$names},\"0\",\"0\"]}";
        $flow = Api::codeberg()->repository('a/b')->requiredChecks('main');
        foreach ([1, 2] as $run) {
            $required = $flow->run(static fn(): Response => new Response(200, [], $body));
            self::assertInstanceOf(Required::class, $required);
            $checks = $required->checks();
            self::assertSame(
                [50_001, 'c0', 'c49999', '0'],
                [\count($checks), $checks[0], $checks[49_999], $checks[50_000]],
                (string) $run,
            );
        }
    }

    public function testAMarkerIsOneThatAnHtmlCommentHoldsWhole(): void
    {
        $github = Api::github()->repository('a/b');
        foreach (['', ' ', 'a--b', '-a', 'a-', 'a<b', 'a>b', "a\nb", "a\rb", str_repeat('m', 1025)] as $marker) {
            try {
                $github->keepComment(On::issue(1), 'bot', $marker, 't');
                self::fail("kept by {$marker}");
            } catch (ForgeError $error) {
                self::assertSame(Kind::BadName, $error->reason());
            }
        }
        self::assertSame(
            'https://api.github.com/repos/a/b/issues/1/comments?per_page=100',
            $github->keepComment(On::issue(1), 'bot', str_repeat('m', 1024), 't')->start()->url->expose(),
        );
        $pull = On::pull(3);
        self::assertSame([true, 3], [$pull->pull, $pull->number]);
        try {
            $github->keepComment(On::issue(-1), 'bot', 'r', 't');
            self::fail('kept on a number less than none');
        } catch (ForgeError $error) {
            self::assertSame(Kind::BadName, $error->reason());
        }
        foreach (['', ' ', "\t\n"] as $author) {
            try {
                $github->keepComment(On::issue(1), $author, 'r', 't');
                self::fail("kept as {$author}");
            } catch (ForgeError $error) {
                self::assertSame(Kind::BadName, $error->reason());
            }
        }
    }
}
