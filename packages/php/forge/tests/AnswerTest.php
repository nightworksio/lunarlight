<?php

declare(strict_types=1);

namespace Lunarlight\Forge\Tests;

use Lunarlight\Forge\Api;
use Lunarlight\Forge\Forge;
use Lunarlight\Forge\ForgeError;
use Lunarlight\Forge\Issue;
use Lunarlight\Forge\Kind;
use Lunarlight\Forge\Release;
use Lunarlight\Http\Done;
use Lunarlight\Http\Response;
use Lunarlight\Http\Unanswered;
use Lunarlight\Problem\Code;
use PHPUnit\Framework\TestCase;

final class AnswerTest extends TestCase
{
    public function testARateLimitIsToldFromARefusedToken(): void
    {
        foreach ([
            [Forge::GitLab, 429, [], '', Kind::RateLimited],
            [Forge::GitHub, 403, [['x-ratelimit-remaining', '0']], '', Kind::RateLimited],
            [Forge::GitLab, 403, [['retry-after', '30']], '', Kind::RateLimited],
            [Forge::GitHub, 403, [], '{"message":"You have exceeded a secondary Rate Limit."}', Kind::RateLimited],
            [Forge::GitLab, 403, [], '{"message":"Rate limit exceeded"}', Kind::Forbidden],
            [Forge::GitHub, 403, [['x-ratelimit-remaining', '12']], '', Kind::Forbidden],
            [Forge::GitHub, 403, [], '', Kind::Forbidden],
            [Forge::GitHub, 401, [], '{"message":"Bad credentials"}', Kind::Unauthorized],
            [Forge::GitHub, 500, [], '', Kind::Answered],
        ] as [$forge, $status, $headers, $body, $kind]) {
            $error = self::refusal($forge, new Response($status, $headers, $body));
            self::assertSame($kind, $error->reason(), "{$status} {$body}");
            self::assertSame($kind->value, $error->kind());
            self::assertSame($status, $error->status);
        }
        $error = self::refusal(Forge::GitLab, new Response(429, [['retry-after', '30']], '{"message":"slow down"}'));
        self::assertSame(30.0, $error->wait);
        self::assertSame("the forge's rate limit was reached (429); it resets in 30s: slow down", $error->getMessage());
        self::assertNull(self::refusal(Forge::Forgejo, new Response(429, [], ''))->wait);
    }

    public function testWhatTheForgeSaidIsKeptShortAndWithheld(): void
    {
        $said = static fn(string $body): ?string => self::refusal(Forge::GitHub, new Response(422, [], $body))->said;
        self::assertSame('Validation Failed', $said('{"message":"Validation Failed","errors":[]}'));
        self::assertSame('{"title":["can\'t be blank"]}', $said('{"message":{"title":["can\'t be blank"]}}'));
        self::assertSame('insufficient_scope', $said('{"error":"insufficient_scope"}'));
        self::assertSame('x', $said('{"message":null,"error":"x"}'));
        self::assertNull($said('{"message":"  "}'));
        self::assertNull($said('{"other":1}'));
        self::assertNull($said('not json'));
        self::assertNull($said('[1]'));
        self::assertNull($said('{"message":"a","message":"b"}'));
        self::assertSame('b', $said('{"other":1,"other":2,"message":"b"}'));
        self::assertNull(self::refusal(Forge::GitHub, new Response(500, [], null))->said);
        self::assertSame(512, mb_strlen($said('{"message":"' . str_repeat('é', 520) . '"}') ?? ''));
        self::assertStringNotContainsString('hunter2', $said('{"message":"bad token: password=hunter2"}') ?? '');
        // A URL's password is known by the `@` after it, which the cut takes away: it is withheld first.
        $password = str_repeat('x', 512);
        self::assertSame(
            'refused https://[REDACTED]@host.example',
            $said("{\"message\":\"refused https://ana:{$password}@host.example\"}"),
        );
    }

    public function testAMessageThatIsNoTextIsWrittenAsTheRustCrateWritesIt(): void
    {
        $said = static fn(string $message): ?string => self::refusal(
            Forge::GitHub,
            new Response(422, [], "{\"message\":{$message}}"),
        )->said;
        foreach ([
            '{"b":1,"a":[true,false,null],"b":2}' => '{"a":[true,false,null],"b":2}',
            '[18446744073709551615,-9223372036854775808,18446744073709551616,-9223372036854775809]' => '[1844674407370'
                . '9551615,-9223372036854775808,1.8446744073709552e+19,-9.223372036854776e+18]',
            '[-0,0,1.0,1e2,0.1,1.5e-7,0.00001,1e16,1e15,123456789012345678e-3,-2.5,1e-400]' => '[-0.0,0,1.0,100.0,0.1,'
                . '1.5e-7,0.00001,1e+16,1000000000000000.0,123456789012345.67,-2.5,0.0]',
            '["\u0001"]' => '["\u0001"]',
            '{"ab":1,"a":2,"é":3,"z":4}' => '{"a":2,"ab":1,"z":4,"é":3}',
        ] as $message => $written) {
            self::assertSame($written, $said($message), $message);
        }
        self::assertNull($said('1e400'));
    }

    public function testASuccessIsReadWhole(): void
    {
        $issue = Api::github()->repository('a/b')->issue(1);
        self::assertSame(Kind::TooLong, self::kindOf(static fn() => $issue->answer(new Response(200, [], null))));
        self::assertSame(Kind::Malformed, self::kindOf(static fn() => $issue->answer(new Response(200, [], '{'))));
        $create = Api::github()->repository('a/b')->openIssue(new \Lunarlight\Forge\NewIssue('t'));
        $pull = '{"number":1,"title":"t","html_url":"u","state":"open","created_at":"2026-01-01T00:00:00Z","pull_reque'
            . 'st":{}}';
        self::assertSame(Kind::Malformed, self::kindOf(static fn() => $create->answer(new Response(201, [], $pull))));
        $step = $issue->answer(new Response(404, [], ''));
        self::assertInstanceOf(Done::class, $step);
        self::assertNull($step->found);
        $release = Api::github()->repository('a/b')->release('v1')->run(
            static fn() => new Response(200, [], '{"tag_name":"v1","html_url":"u"}'),
        );
        self::assertInstanceOf(Release::class, $release);
        self::assertSame(['v1', null, null, false, false, null, 'u', null, null], [
            $release->tag(), $release->name(), $release->body(), $release->draft(), $release->prerelease(),
            $release->upcoming(), $release->url(), $release->created(), $release->published(),
        ]);
    }

    public function testAnAnswerIsReadAsStrictlyAsRustReadsIt(): void
    {
        $issue = static fn(string $members): mixed => Issue::one(
            Forge::GitHub,
            '{"number":1,"title":"t","html_url":"u","state":"open","created_at":"2026-01-01T00:00:00Z"' . $members
                . '}',
        );
        self::assertInstanceOf(Issue::class, $issue(',"labels":[{"name":"a","color":1}],"other":1,"other":2'));
        foreach ([
            ',"title":"again"', ',"labels":null', ',"labels":[{"name":1}]', ',"number":-1', ',"number":1.0',
            ',"number":"1"', ',"number":99999999999999999999', ',"number":9007199254740992', ',"body":1',
            ',"user":{"login":null}', ',"user":1', ',"updated_at":"yesterday"', ',"labels":{}',
        ] as $members) {
            self::assertSame(Kind::Malformed, self::kindOf(static fn() => $issue($members)), $members);
        }
        self::assertSame(Kind::Malformed, self::kindOf(static fn() => Issue::one(Forge::GitHub, '[]')));
        self::assertSame(Kind::Malformed, self::kindOf(static fn() => Issue::page(Forge::GitHub, '{}')));
        $nested = str_repeat('[', 127) . str_repeat(']', 127);
        self::assertSame(Kind::Malformed, self::kindOf(static fn() => Issue::page(Forge::GitHub, "[{$nested}]")));
        $release = static fn(string $members): mixed => Release::one(
            Forge::GitLab,
            '{"tag_name":"v1","_links":{"self":"u"}' . $members . '}',
        );
        self::assertTrue($release(',"upcoming_release":true')->upcoming());
        self::assertNull($release(',"upcoming_release":null')->upcoming());
        self::assertSame(Kind::Malformed, self::kindOf(static fn() => $release(',"upcoming_release":"yes"')));
        self::assertSame(
            Kind::Malformed,
            self::kindOf(static fn() => Release::one(Forge::GitHub, '{"tag_name":"v1","html_url":"u","draft":null}')),
        );
    }

    public function testAnErrorSaysWhatWentWrongAndExplainsItself(): void
    {
        $sentences = [];
        foreach (Kind::cases() as $kind) {
            $error = new ForgeError($kind);
            self::assertSame($kind->value, $error->kind());
            $sentences[$kind->says()] = true;
            $problem = $error->explain(
                Code::declare('https://acme.example/errors', 'ACME-8', 502, 'Forge', 'Look at the forge.'),
            );
            self::assertNotSame('', $problem->what);
            self::assertSame($error->getMessage(), $problem->detail);
        }
        self::assertCount(\count(Kind::cases()), $sentences);
        $todo = static fn(Kind $kind): string => new ForgeError($kind)->explain(
            Code::declare('https://acme.example/errors', 'ACME-8', 502, 'Forge', 'Look at the forge.'),
        )->todo;
        self::assertSame(
            'Name the API by its HTTPS URL, the repository as `owner/name` or a GitLab project\'s full path, give each '
                . 'title, branch, tag and message, and each file by its path, once.',
            $todo(Kind::BadUrl),
        );
        self::assertSame('Read what the branch holds now, then write again against it.', $todo(Kind::Conflict));
        self::assertSame('Name the path of a file.', $todo(Kind::NotAFile));
        self::assertSame('Make the branch, or name one that is there.', $todo(Kind::Missing));
        self::assertSame(
            'Ask it another way the forge takes, such as without labels by name on Forgejo or without a draft on '
                . 'GitLab.',
            $todo(Kind::Unsupported),
        );
        $elsewhere = new ForgeError(Kind::Elsewhere, origin: 'https://other.example');
        self::assertStringEndsWith(' at https://other.example', $elsewhere->getMessage());
        $unanswered = ForgeError::unanswered(Unanswered::TimedOut);
        self::assertSame('unanswered', $unanswered->kind());
        self::assertSame(Unanswered::TimedOut, $unanswered->unanswered);
        self::assertSame('nothing answered: the forge did not answer in time', $unanswered->getMessage());
        foreach (Unanswered::cases() as $why) {
            self::assertNotSame('', $why->says());
            self::assertSame(\in_array($why, [Unanswered::Refused, Unanswered::Unconnected], true), $why->unsent());
        }
    }

    private static function refusal(Forge $forge, Response $response): ForgeError
    {
        try {
            Api::at($forge, $forge->publicApi())->repository('a/b')->issue(1)->answer($response);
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
