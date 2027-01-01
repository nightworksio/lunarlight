<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Ci\Annotation;
use Lunarlight\Ci\Ask;
use Lunarlight\Ci\Asking;
use Lunarlight\Ci\Ci;
use Lunarlight\Ci\IdToken;
use Lunarlight\Ci\IdTokenError;
use Lunarlight\Ci\IdTokenReason;
use Lunarlight\Ci\Level;
use Lunarlight\Ci\Log;
use Lunarlight\Ci\OutputError;
use Lunarlight\Ci\OutputFault;
use Lunarlight\Http\BaseFault;
use Lunarlight\Http\Headers;
use Lunarlight\Http\HttpError;
use Lunarlight\Http\Response;
use Lunarlight\Http\UnansweredKind;
use Lunarlight\Json\Limits;
use Lunarlight\Problem\Code;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\TestCase;
use RuntimeException;
use TypeError;
use ValueError;

/**
 * The extension's ci classes beyond what the vectors ask: each CI told by its variable, a token
 * asked for and read, what each refusal holds, and what no variable of a job is.
 */
final class CiClassesTest extends TestCase
{
    /** An invented token, whose claims are `{"aud":"a"}` and whose signature signs nothing. */
    private const string TOKEN = 'eyJhbGciOiJSUzI1NiJ9.eyJhdWQiOiJhIn0.cw';

    private const string URL = 'https://token.example/idtoken?api-version=2.0';

    public function testTheNamesAreTheCrates(): void
    {
        $crate = Tables::of('ci');
        self::assertIsArray($crate['CIS']);
        self::assertSame(array_column($crate['CIS'], 0), array_column(Ci::cases(), 'value'));
        self::assertSame($crate['ID_TOKEN_KINDS'], array_column(IdTokenReason::cases(), 'value'));
        self::assertSame($crate['MOST_ID_TOKEN_BYTES'], IdToken::MOST_BYTES);
    }

    public function testEachCiIsToldByItsOwnVariable(): void
    {
        $marked = [
            'FORGEJO_ACTIONS' => 'true',
            'GITEA_ACTIONS' => 'true',
            'GITHUB_ACTIONS' => 'true',
            'GITLAB_CI' => 'true',
            'BUILDKITE' => 'true',
            'CIRCLECI' => 'true',
            'TF_BUILD' => 'True',
            'BITBUCKET_BUILD_NUMBER' => '7',
            'BUILD_TAG' => 'jenkins-app-7',
        ];
        $told = [];
        foreach ($marked as $name => $value) {
            $told[] = IdToken::detect([$name => $value]);
        }
        self::assertSame(Ci::cases(), $told);
        self::assertSame(Ci::ForgejoActions, IdToken::detect($marked));
        self::assertNull(IdToken::detect(['GITHUB_ACTIONS' => 'false', 'TF_BUILD' => '']));
        // Another program may set a variable that is no UTF-8, or whose name is a number.
        self::assertSame(Ci::Gitlab, IdToken::detect(['LS' => "\xff", 7 => 'x', 'GITLAB_CI' => 'true']));
    }

    public function testATokenIsAskedForAndReadFromTheAnswer(): void
    {
        $asking = IdToken::find([
            'GITHUB_ACTIONS' => 'true',
            'ACTIONS_ID_TOKEN_REQUEST_URL' => self::URL,
            'ACTIONS_ID_TOKEN_REQUEST_TOKEN' => 'an-invented-request-token',
        ], new Ask(audience: 'a'));
        self::assertInstanceOf(Asking::class, $asking);
        self::assertSame(Ci::GithubActions, $asking->ci);
        $request = $asking->request();
        self::assertSame(self::URL . '&audience=a', $request->url()->expose());
        $token = $asking->read(new Response(200, body: '{"value":"' . self::TOKEN . '"}'));
        self::assertSame(self::TOKEN, $token->expose());
        self::assertSame("the run's ID token", $token->name);
    }

    public function testATokenIsReadFromTheVariableTheJobNames(): void
    {
        $ask = new Ask(variable: 'SIGSTORE_ID_TOKEN', serviceConnection: 'c');
        self::assertSame([null, 'SIGSTORE_ID_TOKEN', 'c'], [$ask->audience, $ask->variable, $ask->serviceConnection]);
        self::assertSame('sigstore', new Ask(audience: 'sigstore')->audience);
        $token = IdToken::find(['GITLAB_CI' => 'true', 'SIGSTORE_ID_TOKEN' => self::TOKEN], $ask);
        self::assertInstanceOf(Secret::class, $token);
        self::assertSame(self::TOKEN, $token->expose());
        $none = Printing::thrown(static fn(): mixed => IdToken::find([]));
        self::assertInstanceOf(IdTokenError::class, $none);
        self::assertSame([IdTokenReason::NoCi, null], [$none->reason, $none->ci]);
        self::assertSame(['id' => 'ci.id_token.no_ci', 'arguments' => []], $none->said());
    }

    public function testARefusalHoldsWhatTheCiAnswered(): void
    {
        $asking = Asking::github(new Secret(self::URL), new Secret('an-invented-request-token'));
        $refused = Printing::thrown(static fn(): mixed => $asking->read(
            new Response(403, new Headers(), 'the job has no id-token permission'),
        ));
        self::assertInstanceOf(IdTokenError::class, $refused);
        self::assertSame(RuntimeException::class, get_parent_class($refused));
        self::assertSame(
            [IdTokenReason::Refused, IdTokenReason::Refused, 'refused', Ci::GithubActions, 403, null, null],
            [
                $refused->reason, $refused->reason(), $refused->kind(), $refused->ci, $refused->status,
                $refused->most, $refused->fault,
            ],
        );
        self::assertSame('the job has no id-token permission', $refused->answered());
        self::assertStringStartsWith(
            'GitHub Actions refused the request for an ID token (403)',
            $refused->getMessage(),
        );
        $refusal = ['id' => 'ci.id_token.refused', 'arguments' => ['ci' => 'GitHub Actions']];
        self::assertSame(
            [
                'id' => 'http.answer.said',
                'arguments' => [
                    'fault' => ['id' => 'http.answer.status', 'arguments' => ['fault' => $refusal, 'status' => 403]],
                    'said' => null,
                ],
            ],
            $refused->said(),
            'what the CI answered is private, and null',
        );
        $code = Code::declare('CI-1', 401, 'No token', 'Grant the job its token.', 'https://acme.example/errors');
        $problem = $refused->explain($code);
        self::assertSame("The run's ID token could not be had.", $problem->what);
        self::assertSame($refused->getMessage(), $problem->detail());
    }

    public function testAnAddressThatIsRefusedSaysWhy(): void
    {
        $refused = Printing::thrown(static fn(): mixed => Asking::github(
            new Secret('http://token.example/'),
            new Secret('an-invented-request-token'),
        ));
        self::assertInstanceOf(IdTokenError::class, $refused);
        self::assertSame([IdTokenReason::Address, BaseFault::Plain], [$refused->reason, $refused->fault]);
        self::assertNull($refused->answered());
    }

    /** What the client said of a request nothing answered is before the refusal, as its cause. */
    public function testARequestNothingAnsweredIsARefusalToo(): void
    {
        $asking = Asking::github(new Secret(self::URL), new Secret('an-invented-request-token'));
        $error = HttpError::of(UnansweredKind::TimedOut, self::URL, 'no answer within 30 seconds');
        $refused = $asking->unanswered($error);
        self::assertSame([IdTokenReason::Unreachable, Ci::GithubActions], [$refused->reason, $refused->ci]);
        $cause = $refused->getPrevious();
        self::assertInstanceOf(HttpError::class, $cause);
        self::assertSame(UnansweredKind::TimedOut, $cause->unanswered);
        self::assertStringContainsString($cause->getMessage(), $refused->getMessage());
    }

    public function testAVariableThatIsNoTextIsRefused(): void
    {
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        $refused = Printing::thrown(static fn(): mixed => IdToken::find(['argv' => ['a']]));
        self::assertSame(
            [TypeError::class, 'a variable of a job is a name and a text'],
            [$refused::class, $refused->getMessage()],
        );
    }

    public function testJsonIsOneLineOfALogInWhichNoCommandIsRead(): void
    {
        self::assertSame('{"note":"\u0023\u0023[error]x"}', Log::inertJson("{\n \"note\": \"##[error]x\"\n}"));
        self::assertNull(Log::inertJson('{'));
        self::assertNull(Log::inertJson('[1, 2, 3]', new Limits()->bytes(4)));
    }

    /** An output that cannot be written is refused as the crate refuses it, and explained as it explains it. */
    public function testAnOutputThatCannotBeWrittenIsRefusedAndExplained(): void
    {
        $refused = Printing::thrown(static fn(): mixed => Log::output('EOF', 'x', 'EOF'));
        self::assertInstanceOf(OutputError::class, $refused);
        self::assertSame(
            [OutputFault::Delimiter, OutputFault::Delimiter, 'delimiter'],
            [$refused->reason, $refused->reason(), $refused->kind()],
        );
        self::assertSame('the delimiter is empty, holds a line break, or is in the name', $refused->getMessage());
        $code = Code::declare('CI-2', 500, 'No output', 'Draw a delimiter.', 'https://acme.example/errors');
        self::assertSame($refused->getMessage(), $refused->explain($code)->detail());
    }

    /** A place below the first, a limit below nothing and a secret no runner masks are refused. */
    public function testWhatNoCommandCanSayIsRefused(): void
    {
        $annotation = new Annotation(Level::Warning, 'x');
        foreach ([
            'a line' => static fn(): mixed => $annotation->line(-1),
            'a line ' => static fn(): mixed => $annotation->endLine(-1),
            'a column' => static fn(): mixed => $annotation->column(-1),
            'a column ' => static fn(): mixed => $annotation->endColumn(-1),
            'a number of bytes' => static fn(): mixed => Log::summary('', [], '', -1),
            'UTF-8' => static fn(): mixed => Log::masks(new Secret("\xff")),
        ] as $what => $refused) {
            $thrown = Printing::thrown($refused);
            self::assertInstanceOf(ValueError::class, $thrown, $what);
            self::assertStringContainsString(trim($what), $thrown->getMessage());
        }
    }
}
