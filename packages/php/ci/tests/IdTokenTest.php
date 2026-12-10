<?php

declare(strict_types=1);

namespace Lunarlight\Ci\Tests;

use LogicException;
use Lunarlight\Ci\Ask;
use Lunarlight\Ci\Asking;
use Lunarlight\Ci\Ci;
use Lunarlight\Ci\IdToken;
use Lunarlight\Ci\IdTokenError;
use Lunarlight\Ci\IdTokenKind;
use Lunarlight\Ci\Variables;
use Lunarlight\Crypto\Base64Url;
use Lunarlight\Http\Done;
use Lunarlight\Http\HttpError;
use Lunarlight\Http\Response;
use Lunarlight\Http\Unanswered;
use Lunarlight\Problem\Code;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * What the vectors do not show of the run's ID token: what a dump shows, and how each refusal is said
 * and explained.
 */
final class IdTokenTest extends TestCase
{
    private const string REQUEST_TOKEN = 'an-invented-request-token';

    /** An invented JWT whose claims are `claims`. */
    private static function jwt(string $claims): string
    {
        return implode('.', array_map(Base64Url::encoded(...), ['{"alg":"RS256"}', $claims, 'an invented signature']));
    }

    private static function github(): Variables
    {
        return new Variables([
            'GITHUB_ACTIONS' => 'true',
            IdToken::GITHUB_REQUEST_URL => 'https://token.example/idtoken?api-version=2.0',
            IdToken::GITHUB_REQUEST_TOKEN => self::REQUEST_TOKEN,
        ]);
    }

    private static function asked(): Asking
    {
        $found = IdToken::find(self::github());
        self::assertInstanceOf(Asking::class, $found);

        return $found;
    }

    public function testADumpShowsNeitherTheVariablesNorTheRequestNorTheToken(): void
    {
        $token = self::jwt('{}');
        $variables = new Variables(['GITLAB_CI' => 'true', 'T' => $token]);
        self::assertSame(['names' => ['GITLAB_CI', 'T']], $variables->__debugInfo());
        // A name of digits is a key PHP holds as a number, and is shown as the name it is.
        self::assertSame(['names' => ['1']], new Variables(['1' => 'x'])->__debugInfo());
        $dumps = [var_export($variables, true), print_r((array) $variables, true), (string) json_encode($variables)];
        foreach ($dumps as $shown) {
            self::assertStringNotContainsString($token, $shown);
        }
        try {
            serialize($variables);
            self::fail('serialised');
        } catch (LogicException) {
        }
        try {
            unserialize(\sprintf('O:%d:"%s":0:{}', \strlen(Variables::class), Variables::class));
            self::fail('unserialised');
        } catch (LogicException) {
        }
        $held = IdToken::find($variables, new Ask(variable: 'T'));
        self::assertInstanceOf(Secret::class, $held);
        $asking = self::asked();
        $dumped = print_r([$held, $asking], true) . var_export($asking->__debugInfo()['ci'], true);
        self::assertStringNotContainsString($token, $dumped);
        self::assertStringNotContainsString(self::REQUEST_TOKEN, $dumped);
        self::assertStringNotContainsString('idtoken', $dumped);
        self::assertSame(
            ['ci' => 'github_actions', 'request' => $asking->request, 'audience' => null],
            $asking->__debugInfo(),
        );
    }

    public function testTheFlowAsksOnceAndIsDoneWithTheToken(): void
    {
        $token = self::jwt('{"aud":"a"}');
        $asking = self::asked();
        self::assertSame($asking->request, $asking->start());
        $done = $asking->answer(new Response(200, [], json_encode(['value' => $token], JSON_THROW_ON_ERROR)));
        self::assertInstanceOf(Done::class, $done);
        self::assertInstanceOf(Secret::class, $done->found);
        self::assertSame($token, $done->found->expose());
    }

    public function testARefusalKeepsItsStatusAndWhatWasSaidWithheld(): void
    {
        $token = implode('', ['ghp', '_0123456789abcdef', 'ABCDEF0123456789abcd']);
        try {
            self::asked()->read(new Response(401, [], "{\"message\":\"Bad credentials\",\"token\":\"{$token}\"}"));
            self::fail('a refusal is refused');
        } catch (IdTokenError $error) {
            self::assertSame(IdTokenKind::Refused, $error->reason);
            self::assertSame(401, $error->status);
            self::assertStringNotContainsString($token, (string) $error->said);
            self::assertStringStartsWith(
                'GitHub Actions refused the request for an ID token with 401: ',
                $error->getMessage(),
            );
            self::assertNotNull($error->getPrevious());
        }
    }

    public function testNothingAnsweringIsUnreachable(): void
    {
        $url = SecretText::of('https://t.example');
        $error = IdTokenError::unreachable(new HttpError(Unanswered::Unconnected, $url, 'down'));
        self::assertSame('unreachable', $error->kind);
        self::assertNull($error->ci);
        self::assertStringStartsWith('the request for an ID token went unanswered: ', $error->getMessage());
        $alone = new IdTokenError(IdTokenKind::Unreachable);
        self::assertSame('the request for an ID token went unanswered', $alone->getMessage());
        $named = self::asked()->unanswered(new HttpError(Unanswered::Unconnected, $url, 'down'));
        self::assertSame(['unreachable', Ci::GithubActions], [$named->kind, $named->ci]);
        self::assertInstanceOf(HttpError::class, $named->getPrevious());
    }

    /** @return iterable<string, array{IdTokenKind, ?Ci, string, non-empty-string}> */
    public static function said(): iterable
    {
        yield 'no CI' => [
            IdTokenKind::NoCi,
            null,
            'no CI known here runs this job, so it has no ID token',
            'Run the job on a CI',
        ];
        yield 'unsupported' => [
            IdTokenKind::Unsupported,
            Ci::Jenkins,
            'Jenkins hands a job no ID token in a way read here; name the variable that holds one',
            'Run the job on a CI',
        ];
        yield 'unnamed on GitLab' => [
            IdTokenKind::Unnamed,
            Ci::GitlabCi,
            "GitLab CI holds an ID token in the variable the job's id_tokens names; name that variable",
            'Give the job',
        ];
        yield 'unnamed on Azure' => [
            IdTokenKind::Unnamed,
            Ci::AzurePipelines,
            'Azure Pipelines makes an ID token for a service connection; name it, or run the step in a task '
                . 'that sets AZURESUBSCRIPTION_SERVICE_CONNECTION_ID',
            'Give the job',
        ];
        yield 'not set' => [
            IdTokenKind::NotSet,
            Ci::Circleci,
            'CircleCI set no variable that holds the ID token',
            'Give the job',
        ];
        yield 'not granted' => [
            IdTokenKind::NotGranted,
            Ci::GithubActions,
            'GitHub Actions hands this job no ACTIONS_ID_TOKEN_REQUEST_URL and ACTIONS_ID_TOKEN_REQUEST_TOKEN; '
                . 'give the job write access to id-token in its permissions',
            'Give the job',
        ];
        yield 'not mapped' => [
            IdTokenKind::NotGranted,
            Ci::AzurePipelines,
            'Azure Pipelines hands this step no SYSTEM_OIDCREQUESTURI and SYSTEM_ACCESSTOKEN; map '
                . "System.AccessToken into the step's environment",
            'Give the job',
        ];
        yield 'address' => [
            IdTokenKind::Address,
            Ci::GithubActions,
            'GitHub Actions names an address for ID tokens that is not https, nor plain http to this machine',
            'Run the job where',
        ];
        yield 'refused' => [
            IdTokenKind::Refused,
            null,
            'the CI refused the request for an ID token',
            'Ask again',
        ];
        yield 'too long' => [
            IdTokenKind::TooLong,
            Ci::GithubActions,
            'GitHub Actions answered the request for an ID token with more than 32768 bytes',
            'Ask again',
        ];
        yield 'unanswered' => [
            IdTokenKind::Unanswered,
            Ci::AzurePipelines,
            'Azure Pipelines answered the request for an ID token with no token',
            'Ask again',
        ];
        yield 'unreadable' => [
            IdTokenKind::Unreadable,
            Ci::GitlabCi,
            'the ID token from GitLab CI is no JWT of at most 16384 bytes',
            'Ask again',
        ];
        yield 'audience' => [
            IdTokenKind::Audience,
            Ci::Circleci,
            'the ID token from CircleCI is not meant for the audience asked',
            'Ask for the audience',
        ];
    }

    /** @param non-empty-string $todo */
    #[DataProvider('said')]
    public function testEachRefusalIsSaidAndExplainedAsTheCrateSaysIt(
        IdTokenKind $kind,
        ?Ci $ci,
        string $says,
        string $todo,
    ): void {
        $error = new IdTokenError($kind, $ci);
        self::assertSame($says, $error->getMessage());
        self::assertSame($kind->value, $error->kind);
        self::assertNull($error->status);
        $code = Code::declare('https://acme.example/errors', 'ACME-1', 500, 'No token', 'Ask again.');
        $problem = $error->explain($code);
        self::assertSame("The run's ID token could not be had.", $problem->what);
        self::assertSame('Nothing that takes the token is reached without it.', $problem->means);
        self::assertStringStartsWith($todo, $problem->todo);
        self::assertSame($says, $problem->detail);
    }

    public function testEveryCiHasItsTitle(): void
    {
        self::assertSame(
            [
                'Forgejo Actions',
                'Gitea Actions',
                'GitHub Actions',
                'GitLab CI',
                'Buildkite',
                'CircleCI',
                'Azure Pipelines',
                'Bitbucket Pipelines',
                'Jenkins',
            ],
            array_map(static fn(Ci $ci): string => $ci->title(), Ci::cases()),
        );
    }
}
