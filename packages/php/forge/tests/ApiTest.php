<?php

declare(strict_types=1);

namespace Lunarlight\Forge\Tests;

use DateTimeImmutable;
use LogicException;
use Lunarlight\Forge\Api;
use Lunarlight\Forge\Forge;
use Lunarlight\Forge\ForgeError;
use Lunarlight\Forge\Kind;
use Lunarlight\Forge\Limits;
use Lunarlight\Forge\NewIssue;
use Lunarlight\Forge\NewPull;
use Lunarlight\Forge\NewRelease;
use Lunarlight\Forge\Token;
use Lunarlight\Forge\Which;
use Lunarlight\Http\Request;
use Lunarlight\Secret\Secret;
use PHPUnit\Framework\TestCase;

final class ApiTest extends TestCase
{
    public function testEachForgeIsNamedAndReachedAtItsPublicInstance(): void
    {
        foreach ([
            [Forge::GitHub, 'github', Api::GITHUB_API, 100, 'per_page'],
            [Forge::GitLab, 'gitlab', Api::GITLAB_API, 100, 'per_page'],
            [Forge::Forgejo, 'forgejo', Api::CODEBERG_API, 50, 'limit'],
        ] as [$forge, $name, $api, $page, $sized]) {
            self::assertSame($name, $forge->name());
            self::assertSame($forge, Forge::named($name));
            self::assertSame($api, $forge->publicApi());
            self::assertSame($page, $forge->page());
            self::assertSame($sized, $forge->sized());
        }
        self::assertNull(Forge::named('gitea'));
        self::assertSame(Api::GITHUB_API, Api::github()->base());
        self::assertSame(Forge::GitLab, Api::gitlab()->forge());
        self::assertSame(Api::CODEBERG_API, Api::codeberg()->base());
    }

    public function testABaseIsWhereATokenMayBeSent(): void
    {
        foreach ([
            'https://ghe.example/api/v3/' => 'https://ghe.example/api/v3',
            'https://Git.Example:443/api/v4' => 'https://Git.Example:443/api/v4',
            'https://git.example//' => 'https://git.example',
        ] as $given => $base) {
            self::assertSame($base, Api::at(Forge::Forgejo, $given)->base());
            self::assertSame($base, Api::atAllowingHttp(Forge::Forgejo, $given)->base());
        }
        foreach (['http://localhost:3000/api/v1', 'http://[::1]:8080', 'http://git.example/api/v4'] as $plain) {
            self::assertSame(Kind::BadUrl, self::refused(static fn() => Api::at(Forge::GitLab, $plain)));
            self::assertSame($plain, Api::atAllowingHttp(Forge::GitLab, $plain)->base());
        }
        foreach ([
            'HTTPS://git.example', 'ftp://git.example', 'https://user@git.example', 'https://git.example/api?x',
            'https://git.example/api#x', 'not a url',
        ] as $refused) {
            self::assertSame(Kind::BadUrl, self::refused(static fn() => Api::atAllowingHttp(Forge::GitLab, $refused)));
        }
    }

    public function testLimitsStayWithinWhatAForgeLists(): void
    {
        $limits = new Limits();
        self::assertSame(100, $limits->pageOn(Forge::GitHub));
        self::assertSame(50, $limits->pageOn(Forge::Forgejo));
        self::assertSame(
            [Api::MOST_ITEMS, Api::MOST_PAGES, Api::MOST_ANSWER_BYTES],
            [$limits->mostItems(), $limits->mostPages(), $limits->mostAnswer()],
        );
        $set = $limits->page(500)->items(0)->pages(0)->answer(9);
        self::assertSame(
            [100, 1, 1, 9],
            [$set->pageOn(Forge::Forgejo), $set->mostItems(), $set->mostPages(), $set->mostAnswer()],
        );
        self::assertSame(1, $limits->page(0)->pageOn(Forge::GitLab));
        self::assertSame([null, 100, 30], [$limits->mostPage(), $set->mostPage(), $limits->page(30)->mostPage()]);
        self::assertSame(0, $limits->answer(-1)->mostAnswer());
        self::assertSame($set, Api::github()->limits($set)->readWithin());
    }

    public function testEachForgeIsSentItsHeadersAndTheTokenAsItTakesOne(): void
    {
        $token = Secret::of('t0ken');
        $github = Api::github()->token(Token::access($token))->limits(new Limits(answer: 7));
        $request = $github->request('GET', Api::GITHUB_API . '/x');
        self::assertSame([
            'Accept: application/vnd.github+json', 'X-GitHub-Api-Version: 2022-11-28', 'User-Agent: lunarlight-forge',
            'Authorization: Bearer t0ken',
        ], self::shown($request));
        self::assertSame(7, $request->mostBytes);
        self::assertTrue($request->repeats());
        self::assertContains(
            'Authorization: Bearer t0ken',
            self::shown(Api::github()->token(Token::job($token))->request('GET', 'u')),
        );
        self::assertSame(
            ['Accept: application/json', 'User-Agent: bot/1', 'Authorization: Bearer t0ken'],
            self::shown(Api::gitlab()->identified('bot/1')->token(Token::access($token))->request('GET', 'u')),
        );
        self::assertSame(
            'JOB-TOKEN: t0ken',
            self::shown(Api::gitlab()->token(Token::job($token))->request('GET', 'u'))[2],
        );
        foreach ([Token::access($token), Token::job($token)] as $given) {
            $forgejo = Api::codeberg()->token($given);
            self::assertSame('Authorization: token t0ken', self::shown($forgejo->request('GET', 'u'))[2]);
            self::assertStringNotContainsString('t0ken', print_r($forgejo, true));
        }
        self::assertCount(2, Api::codeberg()->request('GET', 'u')->headers);
        $posted = Api::codeberg()->request('POST', 'u', '{}');
        self::assertFalse($posted->repeats());
        self::assertSame('application/json', $posted->header('content-type')?->expose());
        self::assertNull($posted->header('authorization'));
        $dumped = print_r($posted, true);
        self::assertStringContainsString('2 bytes', $dumped);
        self::assertStringContainsString('none', print_r(Api::codeberg(), true));
        self::assertStringContainsString('job', print_r(Api::codeberg()->token(Token::job($token)), true));
        self::assertStringContainsString('none', print_r(Api::codeberg()->request('GET', 'u'), true));
    }

    public function testATokenShowsWhetherItIsAJobsAndNeverItsSecret(): void
    {
        $token = Token::job(Secret::named('CI_JOB_TOKEN', 't0ken'));
        ob_start();
        var_dump($token);
        $dumped = (string) ob_get_clean();
        foreach ([$dumped, print_r($token, true), var_export($token, true), json_encode($token)] as $shown) {
            self::assertStringNotContainsString('t0ken', (string) $shown);
        }
        self::assertSame(['job' => true, 'secret' => '[REDACTED:CI_JOB_TOKEN]'], $token->__debugInfo());
        self::assertSame(['job' => false, 'secret' => '[REDACTED]'], Token::access(Secret::of('t0ken'))->__debugInfo());

        $this->expectException(LogicException::class);
        $this->expectExceptionMessage('a token is not serialised');
        serialize($token);
    }

    public function testATokenIsNotMadeFromASerialisedText(): void
    {
        $this->expectException(LogicException::class);
        $this->expectExceptionMessage('a token is not unserialised');
        unserialize('O:22:"Lunarlight\\Forge\\Token":0:{}');
    }

    public function testARepositoryIsNamedBelowItsApiOneSegmentToAName(): void
    {
        $github = Api::github()->repository('acme/app.rs');
        self::assertSame('https://api.github.com/repos/acme/app.rs', $github->url());
        self::assertSame(
            ['acme/app.rs', Forge::GitHub, Api::GITHUB_API],
            [$github->path(), $github->forge(), $github->api()->base()],
        );
        self::assertSame(
            'https://codeberg.org/api/v1/repos/a%20b/c%25d',
            Api::codeberg()->repository('a b/c%d')->url(),
        );
        self::assertSame(
            'https://gitlab.com/api/v4/projects/group%2Fsub%2Fapp',
            Api::gitlab()->repository('group/sub/app')->url(),
        );
        $project = Api::gitlab()->project(42);
        self::assertSame(['https://gitlab.com/api/v4/projects/42', '42'], [$project->url(), $project->path()]);
        self::assertSame(Kind::Unsupported, self::refused(static fn() => Api::github()->project(42)));
        self::assertSame(Kind::BadRepository, self::refused(static fn() => Api::gitlab()->project(-1)));
        foreach ([
            [Api::github(), 'acme'],
            [Api::codeberg(), './app'],
            [Api::gitlab(), 'group//app'],
            [Api::gitlab(), implode('/', array_fill(0, 23, 'g'))],
            [Api::github(), 'a/' . str_repeat('b', 1024)],
        ] as [$api, $path]) {
            self::assertSame(Kind::BadRepository, self::refused(static fn() => $api->repository($path)));
        }
        // A path of millions of slashes is refused by its length, before it is cut into names.
        $slashes = str_repeat('/', 20 * 1024 * 1024);
        memory_reset_peak_usage();
        $before = memory_get_usage();
        self::assertSame(Kind::BadRepository, self::refused(static fn() => Api::gitlab()->repository($slashes)));
        self::assertLessThan($before + 1024 * 1024, memory_get_peak_usage());
    }

    public function testWhatIsAskedIsRefusedBeforeItIsSent(): void
    {
        $github = Api::github()->repository('acme/app');
        $gitlab = Api::gitlab()->repository('acme/app');
        $forgejo = Api::codeberg()->repository('acme/app');
        self::assertSame(Kind::Empty, self::refused(static fn() => $github->openIssue(new NewIssue(" \u{a0}"))));
        self::assertSame(Kind::Empty, self::refused(static fn() => $github->openPull(new NewPull('t', 'h', ' '))));
        self::assertSame(Kind::Empty, self::refused(static fn() => $github->openPull(new NewPull('t', '', 'b'))));
        self::assertSame(Kind::Empty, self::refused(static fn() => $github->publish(new NewRelease(''))));
        self::assertSame(Kind::Empty, self::refused(static fn() => $github->commentOnPull(1, "\n")));
        self::assertSame(
            Kind::Unsupported,
            self::refused(static fn() => $forgejo->openIssue(new NewIssue('t')->labels(['bug']))),
        );
        self::assertSame(
            Kind::Unsupported,
            self::refused(static fn() => $gitlab->openIssue(new NewIssue('t')->labels(['a,b']))),
        );
        self::assertSame(
            Kind::Unsupported,
            self::refused(static fn() => $github->openIssue(new NewIssue('t')->labelIds([1]))),
        );
        self::assertSame(
            Kind::Unsupported,
            self::refused(static fn() => $gitlab->publish(new NewRelease('v1')->prerelease())),
        );
        self::assertSame(
            Kind::Unsupported,
            self::refused(static fn() => $gitlab->publish(new NewRelease('v1')->draft())),
        );
        self::assertSame(
            Kind::Unsupported,
            self::refused(static fn() => $github->pulls(Which::All)->since(new DateTimeImmutable())),
        );
        foreach (['', '.', '..', str_repeat('a', 1025)] as $name) {
            self::assertSame(Kind::BadName, self::refused(static fn() => $github->commit($name)));
            self::assertSame(Kind::BadName, self::refused(static fn() => $github->release($name)));
        }
        self::assertSame(Kind::BadName, self::refused(static fn() => $github->commits('')));
        self::assertSame(Kind::BadName, self::refused(static fn() => $github->commits(str_repeat('a', 1025))));
        self::assertStringEndsWith(
            '&sha=feature%2Fa+b%26c*%7E..',
            $github->commits('feature/a b&c*~..')->start()->url->expose(),
        );
        self::assertStringEndsWith('/commits/v1.0%2Frc', $github->commit('v1.0/rc')->start()->url->expose());
    }

    public function testABodyIsWrittenAsTheRustCrateWritesOne(): void
    {
        $github = Api::github()->repository('acme/app');
        $release = new NewRelease('v1')->target('main')->name('One')->body("é\n\"")->draft()->prerelease();
        self::assertSame(
            '{"body":"é\n\"","draft":true,"name":"One","prerelease":true,"tag_name":"v1","target_commitish":"main"}',
            $github->publish($release)->start()->body(),
        );
        $pull = new NewPull('t', 'h', 'b')->body('x')->draft();
        self::assertSame(
            '{"base":"b","body":"x","draft":true,"head":"h","title":"t"}',
            $github->openPull($pull)->start()->body(),
        );
        self::assertSame(
            '{"labels":[3,4],"title":"t"}',
            Api::codeberg()->repository('a/b')->openIssue(new NewIssue('t')->labelIds([3, 4]))->start()->body(),
        );
        self::assertStringEndsWith('/issues/1/comments', $github->commentOnIssue(1, 'hi')->start()->url->expose());
        self::assertStringEndsWith(
            '/merge_requests/1/notes',
            Api::gitlab()->repository('a/b')->commentOnPull(1, 'hi')->start()->url->expose(),
        );
    }

    /** @return list<string> */
    private static function shown(Request $request): array
    {
        return array_map(static fn(array $header): string => "{$header[0]}: {$header[1]->expose()}", $request->headers);
    }

    private static function refused(callable $asked): ?Kind
    {
        try {
            $asked();
        } catch (ForgeError $error) {
            return $error->reason();
        }

        return null;
    }
}
