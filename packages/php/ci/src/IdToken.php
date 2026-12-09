<?php

declare(strict_types=1);

namespace Lunarlight\Ci;

use Lunarlight\Bytes\Json;
use Lunarlight\Crypto\Base64Url;
use Lunarlight\Http\Base;
use Lunarlight\Http\BaseError;
use Lunarlight\Http\MediaType;
use Lunarlight\Http\Percent;
use Lunarlight\Http\Plain;
use Lunarlight\Http\Request;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use SensitiveParameter;
use stdClass;

/**
 * The run's own OIDC ID token, from what its CI hands the job, as the Rust crate `lunarlight-ci`
 * has it, held to the same vectors.
 *
 * A job that reaches a cloud without a stored secret proves who it is by a token its CI signs for
 * it: the cloud trusts the CI's issuer, and exchanges the token for one of its own. GitHub Actions
 * and Azure Pipelines answer a request the job sends with a token; GitLab CI, CircleCI and Bitbucket
 * Pipelines hold it in a variable from the start. What comes back is a {@see Secret}, which the caller hands to the
 * `oauth` package as a client assertion or as the subject of a token exchange. Every token, every
 * token a request is asked with and the URL it is asked at are secrets, and no error quotes one.
 */
final class IdToken
{
    /** The most bytes an ID token is read in: a CI's is a kilobyte or two, with room for every claim. */
    public const int MOST_BYTES = 16 * 1024;

    /** The most bytes of a CI's answer to a request for a token that are read: the token, twice over. */
    public const int MOST_ANSWER_BYTES = self::MOST_BYTES * 2;

    /** Where GitHub Actions takes a job's requests for ID tokens, set where the job is granted `id-token: write`. */
    public const string GITHUB_REQUEST_URL = 'ACTIONS_ID_TOKEN_REQUEST_URL';

    /** The token a job of GitHub Actions asks for ID tokens with. */
    public const string GITHUB_REQUEST_TOKEN = 'ACTIONS_ID_TOKEN_REQUEST_TOKEN';

    /** Where Azure Pipelines takes a job's requests for ID tokens: its `System.OidcRequestUri`. */
    public const string AZURE_REQUEST_URL = 'SYSTEM_OIDCREQUESTURI';

    /** The job's own access token in Azure Pipelines, given to a step only where it is mapped by this name. */
    public const string AZURE_ACCESS_TOKEN = 'SYSTEM_ACCESSTOKEN';

    /** The service connection a task of Azure's, such as `AzureCLI@2`, sets for the script it runs. */
    public const string AZURE_SERVICE_CONNECTION = 'AZURESUBSCRIPTION_SERVICE_CONNECTION_ID';

    /** The version of Azure DevOps' API a request for a token names. */
    public const string AZURE_API_VERSION = '7.1';

    /** The variables CircleCI holds a job's token in, the newer first. */
    public const array CIRCLECI_TOKENS = ['CIRCLE_OIDC_TOKEN_V2', 'CIRCLE_OIDC_TOKEN'];

    /** The variable Bitbucket Pipelines holds a step's token in, set where the step says `oidc: true`. */
    public const string BITBUCKET_TOKEN = 'BITBUCKET_STEP_OIDC_TOKEN';

    /**
     * The run's ID token, held in a variable, or the request that asks its CI for one: a variable
     * the caller names first, then GitHub Actions' request (Forgejo's and Gitea's where their
     * runner sets the same variables), CircleCI's and Bitbucket Pipelines' variables, and Azure
     * Pipelines' request.
     *
     * @throws IdTokenError where no CI here runs the job, its CI hands no token in a way read here,
     *                      the caller has to name the variable or the service connection, the
     *                      variable is not set, the variables a request is made of are not, or the
     *                      URL to ask is not https; and for a token held, as {@see Asking::read()}
     *                      checks one
     */
    public static function find(Variables $variables, Ask $ask = new Ask()): Secret|Asking
    {
        $ci = Ci::detect($variables) ?? throw new IdTokenError(IdTokenKind::NoCi);
        if ($ask->variable !== null) {
            return self::held($variables, [$ask->variable], $ask, $ci);
        }

        return match ($ci) {
            Ci::GithubActions, Ci::ForgejoActions, Ci::GiteaActions => self::github($variables, $ask, $ci),
            Ci::GitlabCi => throw new IdTokenError(IdTokenKind::Unnamed, $ci),
            Ci::Circleci => self::held($variables, self::CIRCLECI_TOKENS, $ask, $ci),
            Ci::BitbucketPipelines => self::held($variables, [self::BITBUCKET_TOKEN], $ask, $ci),
            Ci::AzurePipelines => self::azure($variables, $ask),
            Ci::Buildkite, Ci::Jenkins => throw new IdTokenError(IdTokenKind::Unsupported, $ci),
        };
    }

    /**
     * `token` as the run's ID token, where it is a JWT of at most {@see IdToken::MOST_BYTES} whose
     * claims are a JSON object, meant for `audience` where one is asked. Its signature is the
     * party's that takes it to check, against the CI's keys.
     *
     * @internal
     *
     * @throws IdTokenError {@see IdTokenKind::Unreadable} or {@see IdTokenKind::Audience}
     */
    public static function checked(#[SensitiveParameter] string $token, ?string $audience, Ci $ci): Secret
    {
        $claims = \strlen($token) > self::MOST_BYTES ? null : self::claims($token);
        if ($claims === null) {
            throw new IdTokenError(IdTokenKind::Unreadable, $ci);
        }
        if ($audience !== null) {
            $named = $claims->aud ?? null;
            $meant = \is_string($named)
                ? $named === $audience
                : \is_array($named) && \in_array($audience, $named, true);
            if (!$meant) {
                throw new IdTokenError(IdTokenKind::Audience, $ci);
            }
        }

        return Secret::named("the run's ID token", $token);
    }

    /**
     * The token the first of `names` that is set holds.
     *
     * @param list<string> $names
     */
    private static function held(Variables $variables, #[SensitiveParameter] array $names, Ask $ask, Ci $ci): Secret
    {
        foreach ($names as $name) {
            $token = $variables->get($name);
            if ($token !== null) {
                return self::checked($token, $ask->audience, $ci);
            }
        }

        throw new IdTokenError(IdTokenKind::NotSet, $ci);
    }

    /**
     * GitHub's request: a `GET` of its URL with the audience as its query's next parameter, as the
     * runner's toolkit asks.
     */
    private static function github(Variables $variables, Ask $ask, Ci $ci): Asking
    {
        $url = $variables->get(self::GITHUB_REQUEST_URL);
        $token = $variables->get(self::GITHUB_REQUEST_TOKEN);
        if ($url === null || $token === null) {
            throw new IdTokenError(IdTokenKind::NotGranted, $ci);
        }
        $url = self::endpoint($url, $ci);
        if ($ask->audience !== null) {
            $url = self::parameter($url, 'audience', $ask->audience);
        }
        $request = new Request(
            'GET',
            SecretText::of(Secret::of($url)),
            [['Accept', SecretText::of(MediaType::JSON)], self::bearer($token)],
            mostBytes: self::MOST_ANSWER_BYTES,
        );

        return new Asking($request, 'value', $ask->audience, $ci);
    }

    /**
     * Azure's request: a `POST` of its URL for the service connection whose federated credential
     * the token is for, carrying the job's access token. Azure makes every token for the audience
     * its federation takes, which the token read is checked to name where one is asked.
     */
    private static function azure(Variables $variables, Ask $ask): Asking
    {
        $ci = Ci::AzurePipelines;
        $url = $variables->get(self::AZURE_REQUEST_URL);
        $token = $variables->get(self::AZURE_ACCESS_TOKEN);
        if ($url === null || $token === null) {
            throw new IdTokenError(IdTokenKind::NotGranted, $ci);
        }
        $connection = $ask->serviceConnection
            ?? $variables->get(self::AZURE_SERVICE_CONNECTION)
            ?? throw new IdTokenError(IdTokenKind::Unnamed, $ci);
        $url = self::parameter(self::endpoint($url, $ci), 'api-version', self::AZURE_API_VERSION);
        $url = self::parameter($url, 'serviceConnectionId', $connection);
        $json = SecretText::of(MediaType::JSON);
        $request = new Request(
            'POST',
            SecretText::of(Secret::of($url)),
            [['Content-Type', $json], ['Accept', $json], self::bearer($token)],
            mostBytes: self::MOST_ANSWER_BYTES,
        );

        return new Asking($request, 'oidcToken', $ask->audience, $ci);
    }

    /** @return array{string, SecretText} */
    private static function bearer(#[SensitiveParameter] string $token): array
    {
        return ['Authorization', SecretText::of('Bearer ')->thenSecret(Secret::of($token))];
    }

    /** `url` as an endpoint a token may be sent to: `https`, or plain `http` to this machine alone. */
    private static function endpoint(#[SensitiveParameter] string $url, Ci $ci): string
    {
        try {
            return Base::endpoint($url, Plain::Loopback)->asStr();
        } catch (BaseError) {
            throw new IdTokenError(IdTokenKind::Address, $ci);
        }
    }

    /** `url` with `name=value` as its query's next parameter, or as its query where it has none. */
    private static function parameter(
        #[SensitiveParameter]
        string $url,
        string $name,
        #[SensitiveParameter]
        string $value,
    ): string {
        return $url . (str_contains($url, '?') ? '&' : '?') . $name . '=' . Percent::encode($value);
    }

    /**
     * The claims of `token`, where it is a compact JWS of three parts in base64url without padding,
     * whose header and claims are JSON objects and whose signature is not empty.
     */
    private static function claims(#[SensitiveParameter] string $token): ?stdClass
    {
        $parts = explode('.', $token);
        if (\count($parts) !== 3 || $parts[2] === '' || Base64Url::decoded($parts[2]) === null) {
            return null;
        }
        $header = self::object($parts[0]);

        return $header === null ? null : self::object($parts[1]);
    }

    private static function object(#[SensitiveParameter] string $part): ?stdClass
    {
        $decoded = Base64Url::decoded($part);
        $value = $decoded === null ? null : Json::tree($decoded);

        return ($value[0] ?? null) instanceof stdClass ? $value[0] : null;
    }
}
