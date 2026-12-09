<?php

declare(strict_types=1);

namespace Lunarlight\Forge\Tests;

use Lunarlight\Forge\Api;
use Lunarlight\Forge\Comment;
use Lunarlight\Forge\Commit;
use Lunarlight\Forge\Forge;
use Lunarlight\Forge\ForgeError;
use Lunarlight\Forge\Issue;
use Lunarlight\Forge\Kind;
use Lunarlight\Forge\NewIssue;
use Lunarlight\Forge\NewRelease;
use Lunarlight\Forge\PullRequest;
use Lunarlight\Forge\Release;
use Lunarlight\Forge\Repository;
use Lunarlight\Forge\State;
use Lunarlight\Forge\Token;
use Lunarlight\Http\Response;
use Lunarlight\Secret\Secret;
use PHPUnit\Framework\TestCase;

final class ReadTest extends TestCase
{
    /** Each answer is read once a member is written once, and refused where the member is written twice. */
    public function testAMemberThatIsReadIsRefusedWrittenTwice(): void
    {
        $at = '"created_at":"2026-01-01T00:00:00Z"';
        $issue = '"number":1,"title":"t","html_url":"u","state":"open",' . $at;
        $pull = '"number":1,"title":"t","html_url":"u","state":"open",' . $at;
        foreach ([
            'a GitLab note' => [
                Forge::GitLab,
                Comment::one(...),
                '{"id":1,' . $at . '}',
                '{"id":1,"id":2,' . $at . '}',
            ],
            'a GitLab note\'s author' => [
                Forge::GitLab,
                Comment::one(...),
                '{"id":1,"author":{"username":"a"},' . $at . '}',
                '{"id":1,"author":{"username":"a"},"author":{"username":"b"},' . $at . '}',
            ],
            'a GitLab account' => [
                Forge::GitLab,
                Comment::one(...),
                '{"id":1,"author":{"username":"a"},' . $at . '}',
                '{"id":1,"author":{"username":"a","username":"b"},' . $at . '}',
            ],
            'a GitHub comment' => [
                Forge::GitHub,
                Comment::one(...),
                '{"id":1,' . $at . '}',
                '{"id":1,"id":2,' . $at . '}',
            ],
            'a GitHub comment\'s user' => [
                Forge::GitHub,
                Comment::one(...),
                '{"id":1,"user":{"login":"a"},' . $at . '}',
                '{"id":1,"user":{"login":"a"},"user":{"login":"b"},' . $at . '}',
            ],
            'a GitHub account' => [
                Forge::GitHub,
                Comment::one(...),
                '{"id":1,"user":{"login":"a"},' . $at . '}',
                '{"id":1,"user":{"login":"a","login":"b"},' . $at . '}',
            ],
            'a commit\'s message' => [
                Forge::GitHub,
                Commit::one(...),
                '{"sha":"s","commit":{"message":"m"}}',
                '{"sha":"s","commit":{"message":"m","message":"n"}}',
            ],
            'a commit\'s account' => [
                Forge::GitHub,
                Commit::one(...),
                '{"sha":"s","commit":{"message":"m"},"author":{"login":"a"}}',
                '{"sha":"s","commit":{"message":"m"},"author":{"login":"a","login":"b"}}',
            ],
            'a commit\'s parent' => [
                Forge::GitHub,
                Commit::one(...),
                '{"sha":"s","commit":{"message":"m"},"parents":[{"sha":"p"}]}',
                '{"sha":"s","commit":{"message":"m"},"parents":[{"sha":"p","sha":"q"}]}',
            ],
            'a commit\'s author' => [
                Forge::GitHub,
                Commit::one(...),
                '{"sha":"s","commit":{"message":"m","author":{"name":"a","email":"e"}}}',
                '{"sha":"s","commit":{"message":"m","author":{"name":"a","name":"b","email":"e"}}}',
            ],
            'a label' => [
                Forge::GitHub,
                Issue::one(...),
                '{' . $issue . ',"labels":[{"name":"a"}]}',
                '{' . $issue . ',"labels":[{"name":"a","name":"b"}]}',
            ],
            'a branch' => [
                Forge::GitHub,
                PullRequest::one(...),
                '{' . $pull . ',"head":{"ref":"a"}}',
                '{' . $pull . ',"head":{"ref":"a","ref":"b"}}',
            ],
            'a GitLab release\'s links' => [
                Forge::GitLab,
                Release::one(...),
                '{"tag_name":"v1","_links":{"self":"u"}}',
                '{"tag_name":"v1","_links":{"self":"u","self":"w"}}',
            ],
        ] as $case => [$forge, $read, $once, $twice]) {
            self::assertNotNull($read($forge, $once), $case);
            self::assertSame(Kind::Malformed, self::kindOf(static fn() => $read($forge, $twice)), $case);
        }
    }

    public function testANumberIsAWholeNumberWrittenAsOne(): void
    {
        $issue = static fn(string $number): ?Issue => Issue::one(
            Forge::GitHub,
            '{"number":' . $number . ',"title":"t","html_url":"u","state":"open","created_at":"2026-01-01T00:00:00Z"}',
        );
        self::assertSame(0, $issue('0')?->number());
        self::assertSame(Repository::MOST_NUMBER, $issue((string) Repository::MOST_NUMBER)?->number());
        foreach (['"1"', '-1', '1.5', '1e3', '10.0', '01', '9007199254740992', '12345678901234567'] as $refused) {
            self::assertSame(Kind::Malformed, self::kindOf(static fn() => $issue($refused)), $refused);
        }
    }

    public function testAGitLabCommitNamesWhoeverItNamesAnyPartOf(): void
    {
        $commit = static fn(string $members): Commit => Commit::one(
            Forge::GitLab,
            '{"id":"s","message":"m"' . $members . '}',
        );
        $named = $commit(',"author_name":"A"')->author();
        self::assertSame(['A', ''], [$named?->name(), $named?->email()]);
        $mailed = $commit(',"committer_email":"e"')->committer();
        self::assertSame(['', 'e'], [$mailed?->name(), $mailed?->email()]);
        self::assertNull($commit(',"author_name":"A"')->committer());
        self::assertNull($commit(',"authored_date":"2026-01-01T00:00:00Z"')->author());
    }

    public function testAPageOfIssuesIsAListWithoutThePullRequests(): void
    {
        $item = static fn(int $number, string $more): string => '{"number":' . $number
            . ',"title":"t","html_url":"u","state":"open","created_at":"2026-01-01T00:00:00Z"' . $more . '}';
        [$issues, $listed] = Issue::page(
            Forge::GitHub,
            '[' . $item(1, ',"pull_request":{}') . ',' . $item(2, '') . ']',
        );
        self::assertSame(2, $listed);
        self::assertSame([0], array_keys($issues));
        self::assertSame(2, $issues[0]->number());
    }

    public function testAGitLabMergeRequestOpenedIsOpen(): void
    {
        $request = PullRequest::one(
            Forge::GitLab,
            '{"iid":1,"title":"t","web_url":"u","state":"opened","created_at":"2026-01-01T00:00:00Z"}',
        );
        self::assertSame(State::Open, $request->state());
    }

    public function testWhatTheForgeSaidIsItsMessageBeforeItsError(): void
    {
        $said = static fn(string $body): ?string => self::refusal(new Response(422, [], $body))->said;
        self::assertSame('a', $said('{"message":"a","error":"b"}'));
        self::assertSame('b', $said('{"message":null,"error":"b"}'));
        self::assertNull($said('{"message":" \n"}'));
        self::assertSame("\u{2003}x", $said('{"message":" x"}'));
    }

    public function testANumberThatIsNoWholeOneIsWrittenAsTheRustCrateWritesADouble(): void
    {
        $said = static fn(string $message): ?string => self::refusal(
            new Response(422, [], "{\"message\":[{$message}]}"),
        )->said;
        foreach ([
            '1234567890123456.8' => '1234567890123456.8',
            '123456789012345.67' => '123456789012345.67',
            '1e-6' => '1e-6',
            '1.5e-6' => '1.5e-6',
            '0.000015' => '0.000015',
            '-1e-400' => '-0.0',
            '-0.0' => '-0.0',
            '0e5' => '0.0',
            '1e17' => '1e+17',
            '1.25e17' => '1.25e+17',
            '-2.5e-9' => '-2.5e-9',
            '0.3' => '0.3',
            '0.1e1' => '1.0',
            '5e-324' => '5e-324',
            '1.7976931348623157e308' => '1.7976931348623157e+308',
        ] as $written => $double) {
            self::assertSame("[{$double}]", $said($written), $written);
        }
    }

    public function testAnErrorSaysItsStatusItsOriginAndItsWaitInWholeSeconds(): void
    {
        $elsewhere = new ForgeError(Kind::Elsewhere, 302, origin: 'https://other.example');
        self::assertSame(Kind::Elsewhere->says() . ' (302) at https://other.example', $elsewhere->getMessage());
        self::assertStringEndsWith(
            '; it resets in 30s',
            new ForgeError(Kind::RateLimited, 429, wait: 30.7)->getMessage(),
        );
        self::assertStringEndsWith(
            '; it resets in 10000000000000000s',
            new ForgeError(Kind::RateLimited, 429, wait: 1e16)->getMessage(),
        );
    }

    public function testAnApiShowsItsForgeBaseTokenAndAgent(): void
    {
        $secret = Secret::of('t0ken');
        self::assertSame(
            [
                'forge' => 'gitlab',
                'base' => Api::GITLAB_API,
                'token' => 'access ' . $secret->redacted(),
                'agent' => 'bot/1',
            ],
            Api::gitlab()->identified('bot/1')->token(Token::access($secret))->__debugInfo(),
        );
        self::assertSame('0', Api::gitlab()->project(0)->path());
    }

    public function testWhatIsOpenedIsAsGivenAndNoMore(): void
    {
        $names = (static function () {
            yield 'first' => 'bug';
            yield 'second' => 'ui';
        })();
        $ids = (static function () {
            yield 'first' => 3;
        })();
        $issue = new NewIssue('t')->labels($names)->labelIds($ids);
        self::assertSame([['bug', 'ui'], [3]], [$issue->labels, $issue->labelIds]);
        $release = new NewRelease('v1');
        self::assertSame([false, false], [$release->draft, $release->prerelease]);
        $longest = str_repeat('a', Repository::MOST_NAME);
        $github = Api::github()->repository('a/b');
        self::assertStringEndsWith("/commits/{$longest}", $github->commit($longest)->start()->url->expose());
        self::assertStringEndsWith("&sha={$longest}", $github->commits($longest)->start()->url->expose());
    }

    public function testALinkOfASpecialSchemeThatIsNoUrlIsRefused(): void
    {
        $listing = Api::github()->repository('a/b')->releases();
        $listing->start();
        $error = null;
        try {
            $listing->answer(new Response(200, [['Link', '<HTTP://>; rel=next']], '[{"tag_name":"v","html_url":"u"}]'));
        } catch (ForgeError $refused) {
            $error = $refused;
        }
        self::assertSame(Kind::BadLink, $error?->reason());
    }

    private static function refusal(Response $response): ForgeError
    {
        try {
            Api::github()->repository('a/b')->issue(1)->answer($response);
        } catch (ForgeError $error) {
            return $error;
        }
        self::fail('it was not refused');
    }

    private static function kindOf(callable $asked): ?Kind
    {
        try {
            $asked();
        } catch (ForgeError $error) {
            return $error->reason();
        }

        return null;
    }
}
