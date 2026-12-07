<?php

declare(strict_types=1);

namespace Lunarlight\Forge\Tests;

use Lunarlight\Forge\Api;
use Lunarlight\Forge\Comment;
use Lunarlight\Forge\Done;
use Lunarlight\Forge\ForgeError;
use Lunarlight\Forge\Internal\Links;
use Lunarlight\Forge\Kind;
use Lunarlight\Forge\Limits;
use Lunarlight\Forge\Listed;
use Lunarlight\Forge\PullRequest;
use Lunarlight\Forge\Request;
use Lunarlight\Forge\Send;
use Lunarlight\Forge\Unanswered;
use Lunarlight\Http\Response;
use PHPUnit\Framework\TestCase;

final class ListingTest extends TestCase
{
    public function testTheLinksOfRfc8288AreRead(): void
    {
        $links = static fn(string ...$values): ?array => Links::of(new Response(200, array_values(array_map(static fn(string $value): array => ['Link', $value], $values)), ''));
        self::assertSame(
            [['a', ['next', 'prev']], ['b', ['last']], ['c', []]],
            $links('<a>; rel="next prev"; title="x \" y", , <b>;REL=last;rel=first; x', '<c>; anchor=x'),
        );
        self::assertSame('a', Links::target($links('<a>; rel=NEXT') ?? [], 'next'));
        self::assertNull(Links::target($links('<a>; rel=prev') ?? [], 'next'));
        self::assertCount(1, Links::of(new Response(200, [['link', '<a>; rel=next']], '')) ?? []);
        foreach ([
            'a; rel=next', '<a', '<a b>', '<a>; rel="next', "<a>; rel=\"\u{1}\"", '<a>; =x', '<a>; rel=', '<a> <b>',
            '<a>' . str_repeat('; x', 17), implode(',', array_fill(0, 65, '<a>')),
        ] as $bad) {
            self::assertNull($links($bad), $bad);
        }
        self::assertNull($links(implode(',', array_fill(0, 33, '<a>')), implode(',', array_fill(0, 32, '<a>'))));
        self::assertNull($links('<' . str_repeat('a', 16 << 10) . '>'));
    }

    public function testAListingGoesPageByPageBelowItsApiAlone(): void
    {
        $listing = Api::at(\Lunarlight\Forge\Forge::GitHub, 'https://ghe.example/api/v3')
            ->limits(new Limits(1, 3, 9))
            ->repository('a/b')
            ->releases();
        $page = '[{"tag_name":"v","html_url":"u"}]';
        self::assertSame('https://ghe.example/api/v3/repos/a/b/releases?per_page=1', $listing->start()->url);
        $next = $listing->answer(new Response(200, [['Link', '<releases?per_page=1&page=2>; rel=next']], $page));
        self::assertInstanceOf(Send::class, $next);
        self::assertSame('https://ghe.example/api/v3/repos/a/b/releases?per_page=1&page=2', $next->request->url);
        self::assertSame(Kind::BadLink, self::refused(static fn() => $listing->answer(new Response(200, [['Link', '<http://[>; rel=next']], $page)))?->reason());
        foreach ([
            'https://other.example/api/v3/x' => 'https://other.example',
            '/api/v4/x' => 'https://ghe.example',
            'mailto:a@b' => null,
        ] as $link => $origin) {
            $listing->start();
            $error = self::refused(static fn() => $listing->answer(new Response(200, [['Link', "<{$link}>; rel=next"]], $page)));
            self::assertSame([Kind::Elsewhere, $origin], [$error?->reason(), $error?->origin], $link);
        }
        $listing->start();
        $listing->answer(new Response(200, [], $page));
        $listing->answer(new Response(200, [], $page));
        $stopped = $listing->answer(new Response(200, [], $page));
        self::assertInstanceOf(Done::class, $stopped);
        self::assertInstanceOf(Listed::class, $stopped->found);
        self::assertSame([3, false], [\count($stopped->found->items()), $stopped->found->whole()]);
        $listing->start();
        self::assertSame(Kind::Answered, self::refused(static fn() => $listing->answer(new Response(500, [], '')))?->reason());
        $forgejo = Api::codeberg()->repository('a/b')->releases();
        $forgejo->start();
        $next = $forgejo->answer(new Response(200, [], $page));
        self::assertInstanceOf(Send::class, $next);
        self::assertSame('https://codeberg.org/api/v1/repos/a/b/releases?limit=50&page=2', $next->request->url);
        self::assertSame(Kind::Answered, self::refused(static fn() => $forgejo->answer(new Response(404, [], '')))?->reason());
        $forgejo->start();
        $done = $forgejo->answer(new Response(404, [], ''));
        self::assertInstanceOf(Done::class, $done);
        self::assertNull($done->found);
    }

    public function testAFlowIsRunWithAnyClient(): void
    {
        $asked = [];
        $listed = Api::github()->limits(new Limits(1))->repository('a/b')->releases()->run(static function (Request $request) use (&$asked): Response {
            $asked[] = $request->url;

            return new Response(200, [], \count($asked) < 3 ? '[{"tag_name":"v","html_url":"u"}]' : '[]');
        });
        self::assertInstanceOf(Listed::class, $listed);
        self::assertSame([2, true, 3], [\count($listed->items()), $listed->whole(), \count($asked)]);
        $made = Api::gitlab()->repository('a/b')->commentOnIssue(3, 'hi')->run(
            static fn(): Response => new Response(201, [], '{"id":7,"body":null,"created_at":"2026-01-01T00:00:00Z"}'),
        );
        self::assertInstanceOf(Comment::class, $made);
        self::assertSame([7, '', null, null], [$made->id(), $made->body(), $made->url(), $made->author()]);
        $merge = static fn(string $state): PullRequest => PullRequest::one(
            \Lunarlight\Forge\Forge::GitLab,
            "{\"iid\":1,\"title\":\"t\",\"web_url\":\"u\",\"state\":\"{$state}\",\"created_at\":\"2026-01-01T00:00:00Z\",\"work_in_progress\":true,\"merged_by\":{\"username\":\"a\"},\"merge_user\":{\"username\":\"b-bot\"}}",
        );
        self::assertSame([\Lunarlight\Forge\State::Open, true], [$merge('locked')->state(), $merge('locked')->draft()]);
        self::assertSame(['b-bot', true], [$merge('merged')->mergedBy()?->login(), $merge('merged')->mergedBy()?->bot()]);
        $this->expectExceptionObject(ForgeError::unanswered(Unanswered::TimedOut));
        Api::github()->repository('a/b')->issue(1)->run(static fn(): never => throw ForgeError::unanswered(Unanswered::TimedOut));
    }

    public function testANumberIsNoneOrMore(): void
    {
        $github = Api::github()->repository('a/b');
        self::assertSame(Kind::BadName, self::refused(static fn() => $github->issue(-1))?->reason());
        self::assertSame(Kind::BadName, self::refused(static fn() => $github->pull(-1))?->reason());
        self::assertSame(Kind::BadName, self::refused(static fn() => $github->commentOnIssue(-1, 'hi'))?->reason());
        self::assertSame(Kind::BadName, self::refused(static fn() => Api::gitlab()->repository('a/b')->commentOnPull(-1, 'hi'))?->reason());
        self::assertStringEndsWith('/merge_requests/0', Api::gitlab()->repository('a/b')->pull(0)->start()->url);
        $most = \Lunarlight\Forge\Repository::MOST_NUMBER;
        self::assertStringEndsWith("/issues/{$most}", $github->issue($most)->start()->url);
        self::assertSame(Kind::BadName, self::refused(static fn() => $github->issue($most + 1))?->reason());
        $forgejo = Api::codeberg()->repository('a/b');
        self::assertSame("{\"labels\":[{$most}],\"title\":\"t\"}", $forgejo->openIssue(new \Lunarlight\Forge\NewIssue('t')->labelIds([$most]))->start()->body);
        foreach ([-1, $most + 1] as $id) {
            self::assertSame(Kind::BadName, self::refused(static fn() => $forgejo->openIssue(new \Lunarlight\Forge\NewIssue('t')->labelIds([$id])))?->reason());
            self::assertSame(Kind::Unsupported, self::refused(static fn() => $github->openIssue(new \Lunarlight\Forge\NewIssue('t')->labelIds([$id])))?->reason());
        }
        self::assertSame(Kind::BadRepository, self::refused(static fn() => Api::gitlab()->project($most + 1))?->reason());
        self::assertStringEndsWith("/projects/{$most}", Api::gitlab()->project($most)->url());
    }

    private static function refused(callable $asked): ?ForgeError
    {
        try {
            $asked();
        } catch (ForgeError $error) {
            return $error;
        }

        return null;
    }
}
