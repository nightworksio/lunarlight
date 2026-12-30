<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use Closure;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Http\Method;
use Lunarlight\Http\Response;
use Lunarlight\OAuth\AccessToken;
use Lunarlight\OAuth\AccessTokens;
use Lunarlight\OAuth\BearerChallenge;
use Lunarlight\OAuth\BearerFault;
use Lunarlight\OAuth\Client;
use Lunarlight\OAuth\Introspector;
use Lunarlight\OAuth\Metadata;
use Lunarlight\OAuth\ProtectedResource;
use Lunarlight\OAuth\ProviderKeys;
use Lunarlight\OAuth\Refused;
use Lunarlight\OAuth\TokenForm;
use Lunarlight\Secret\Secret;
use RuntimeException;

/**
 * The cases of `vectors/oauth/` of an API: its checks of the tokens it is handed, by itself and by
 * introspection, its metadata and its challenge. OAuthVectorsTest answers each by it, with the
 * helpers it shares with the other families.
 */
trait OAuthResourceCases
{
    /** Where the opaque tokens of `introspection/check/` are asked after. */
    private const string INTROSPECTED = 'https://id.example/introspect';

    /** Where the keys of `issuer` are. */
    private static function keysUri(string $issuer): string
    {
        return rtrim($issuer, '/') . '/keys';
    }

    /** The keys of `issuer`, at its {@see self::keysUri()}. */
    private static function issuerKeys(string $issuer): ProviderKeys
    {
        $document = json_encode(
            ['issuer' => $issuer, 'jwks_uri' => self::keysUri($issuer)],
            JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES,
        );

        return new ProviderKeys(Metadata::read(new Response(200, null, $document), $issuer));
    }

    /**
     * The form `given` says.
     *
     * @return Closure(): TokenForm
     */
    private static function form(Input $given): Closure
    {
        $client = $given->text('client');
        $id = $given->has('id') ? [$given->maybe('id')] : [];
        [$scopes, $listed] = [$given->maybe('scopes'), $given->maybe('scopes_listed')];
        $roles = $given->has('roles') ? $given->texts('roles') : null;
        [$issuer, $neverFor] = [$given->maybe('issuer'), $given->texts('never_for')];
        $toldBy = array_map(
            static fn(Input $tell): array => [$tell->maybe('claim'), $tell->maybe('text'), $tell->any('audience')],
            $given->objects('told_by'),
        );

        return static function () use ($client, $id, $scopes, $listed, $roles, $issuer, $neverFor, $toldBy): TokenForm {
            $form = TokenForm::plain($client);
            if ($id !== []) {
                $form = $id[0] === null ? $form->withoutId() : $form->idIn($id[0]);
            }
            $form = $scopes === null ? $form : $form->scopesIn($scopes);
            $form = $listed === null ? $form : $form->scopesListedIn($listed);
            $form = $roles === null ? $form : $form->rolesIn($roles);
            $form = $issuer === null ? $form : $form->ofIssuer($issuer);
            foreach ($neverFor as $audience) {
                $form = $form->neverFor($audience);
            }
            foreach ($toldBy as [$claim, $said, $audience]) {
                $form = match (true) {
                    $claim !== null && $said !== null => $form->toldByText($claim, $said),
                    $claim !== null => $form->toldByClaim($claim),
                    $audience === true => $form->toldByAudience(),
                    default => throw new RuntimeException('a form is told by a claim, a text or the audience'),
                };
            }

            return $form;
        };
    }

    /**
     * What an API that takes the JWT access tokens `input` names makes of its token, written as
     * `form` has them, or as RFC 9068 has them where it is left out.
     *
     * @param (Closure(): TokenForm)|null $form
     * @return Closure(): array<string, mixed>
     */
    private static function access(Input $input, ?Closure $form): Closure
    {
        [$issuers, $audiences] = [$input->texts('issuers'), $input->texts('audiences')];
        $algorithms = array_map(
            static fn(string $name): Algorithm => Algorithm::fromJws($name) ?? throw new RuntimeException($name),
            $input->texts('algorithms'),
        );
        $leeway = $input->has('leeway') ? $input->number('leeway') : null;
        [$answer, $at, $token] = [self::answering($input), $input->text('at'), $input->text('token')];

        return static function () use ($issuers, $audiences, $algorithms, $leeway, $form, $answer, $at, $token): array {
            $api = new AccessTokens(self::issuerKeys($issuers[0]), $audiences[0], $algorithms, $form?->__invoke());
            foreach (\array_slice($issuers, 1) as $issuer) {
                $api = $api->withIssuer(self::issuerKeys($issuer));
            }
            foreach (\array_slice($audiences, 1) as $audience) {
                $api = $api->withAudience($audience);
            }
            $api = $leeway === null ? $api : $api->leeway($leeway);
            // The issuer that is asked is the one the token names, so its answer is given at the
            // last, which a case with several has its token name.
            $client = self::service($answer, Method::Get, self::keysUri($issuers[\count($issuers) - 1]));
            $clock = self::at($at);

            return self::told($client, static fn(): AccessToken => $api->check($client, Secret::of($token), $clock));
        };
    }

    /**
     * What came of the token `checked` checks, as a vector writes it: whether `client` was asked,
     * and the token as it is read, or why it is refused.
     *
     * @param Closure(): AccessToken $checked
     * @return array<string, mixed>
     */
    private static function told(Scripted $client, Closure $checked): array
    {
        try {
            $token = $checked();
        } catch (Refused $refused) {
            $told = ['asked' => $client->asked(), 'failed' => $refused->kind()];
            if ($refused->unchecked !== null) {
                $told['why'] = $refused->unchecked->kind();
            }

            return $told;
        }

        return ['asked' => $client->asked(), 'token' => [
            'issuer' => $token->issuer,
            'audiences' => $token->audiences,
            'subject' => $token->subject(),
            'client_id' => $token->clientId,
            'id' => $token->id(),
            'issued' => $token->issued?->getTimestamp(),
            'expires' => $token->expires?->getTimestamp(),
            'scopes' => $token->scopes,
            'roles' => $token->roles,
            'groups' => $token->groups,
            'entitlements' => $token->entitlements,
        ]];
    }

    /** @return Closure(): array<string, mixed> */
    private static function introspectionRequest(Input $input): Closure
    {
        [$endpoint, [$client, $bound]] = [$input->text('endpoint'), self::client($input)];
        [$allowing, $token] = [self::allowingHttp($input), $input->text('token')];

        return static function () use ($endpoint, $client, $bound, $allowing, $token): array {
            $api = $allowing
                ? Introspector::newAllowingHttp($endpoint, $client())
                : new Introspector($endpoint, $client());
            $inactive = Scripted::answering(Method::Post, $endpoint, new Response(200, null, '{"active":false}'));
            try {
                $api->check($inactive, Secret::of($token));
                throw new RuntimeException('an inactive token is taken');
            } catch (Refused $refused) {
                self::assertSame('inactive', $refused->kind());
            }
            self::assertCount(1, $inactive->sent, 'one request is sent');

            return self::sent($inactive->sent[0], false, $bound);
        };
    }

    /** @return Closure(): list<array<string, mixed>> */
    private static function introspected(Input $input): Closure
    {
        $issuer = $input->maybe('issuer');
        [$audiences, $prefixes] = [$input->texts('audiences'), $input->texts('prefixes')];
        $settings = [];
        foreach (
            [
                'leeway' => static fn(Introspector $api, int $seconds): Introspector => $api->leeway($seconds),
                'keep' => static fn(Introspector $api, int $seconds): Introspector => $api->keep($seconds),
                'keep_refused' => static fn(Introspector $api, int $seconds): Introspector => $api->keepRefused(
                    $seconds,
                ),
            ] as $name => $setting
        ) {
            if ($input->has($name)) {
                $settings[] = [$setting, $input->number($name)];
            }
        }
        $steps = array_map(
            static fn(Input $step): array => [$step->text('at'), $step->text('token'), self::answering($step)],
            $input->objects('steps'),
        );

        return static function () use ($issuer, $audiences, $prefixes, $settings, $steps): array {
            $api = new Introspector(self::INTROSPECTED, Client::basic('notes-api', Secret::of('s3cr3t')));
            $api = $issuer === null ? $api : $api->issuer($issuer);
            foreach ($audiences as $audience) {
                $api = $api->audience($audience);
            }
            foreach ($prefixes as $prefix) {
                $api = $api->prefix($prefix);
            }
            foreach ($settings as [$setting, $seconds]) {
                $api = $setting($api, $seconds);
            }
            $answers = [];
            foreach ($steps as [$at, $token, $answer]) {
                $client = self::service($answer, Method::Post, self::INTROSPECTED);
                $clock = self::at($at);
                $answers[] = self::told(
                    $client,
                    static fn(): AccessToken => $api->check($client, Secret::of($token), $clock),
                );
            }

            return $answers;
        };
    }

    /** @return Closure(): array<string, string> */
    private static function resourceWrite(Input $input): Closure
    {
        [$resource, $allowing] = [$input->text('resource'), self::allowingHttp($input)];
        [$servers, $scopes] = [$input->texts('authorization_servers'), $input->texts('scopes')];
        [$methods, $name] = [$input->texts('bearer_methods'), $input->maybe('name')];

        return static function () use ($resource, $allowing, $servers, $scopes, $methods, $name): array {
            $api = $allowing ? ProtectedResource::newAllowingHttp($resource) : new ProtectedResource($resource);
            foreach ($servers as $issuer) {
                $api = $api->authorizationServer($issuer);
            }
            foreach ($scopes as $scope) {
                $api = $api->scope($scope);
            }
            foreach ($methods as $method) {
                $api = $api->bearerMethod($method);
            }
            $api = $name === null ? $api : $api->named($name);

            return ['url' => $api->metadataUrl, 'document' => $api->document()];
        };
    }

    /** @return Closure(): array<string, mixed> */
    private static function resourceRead(Input $input): Closure
    {
        $response = self::answeredWith($input->number('status'), $input->maybe('body'));
        [$resource, $allowing] = [$input->text('resource'), self::allowingHttp($input)];

        return static function () use ($response, $resource, $allowing): array {
            $api = $allowing
                ? ProtectedResource::readAllowingHttp($response, $resource)
                : ProtectedResource::read($response, $resource);

            return [
                'resource' => $api->resource,
                'authorization_servers' => $api->authorizationServers,
                'scopes' => $api->scopes,
                'bearer_methods' => $api->bearerMethods,
                'name' => $api->name,
            ];
        };
    }

    /** @return Closure(): array{status: int, header: string} */
    private static function challenge(Input $input): Closure
    {
        [$realm, $scopes, $resource] = [$input->maybe('realm'), $input->texts('scopes'), $input->maybe('resource')];
        [$fault, $refused] = [$input->maybe('fault'), $input->maybe('refused')];

        return static function () use ($realm, $scopes, $resource, $fault, $refused): array {
            $made = new BearerChallenge();
            $made = $realm === null ? $made : $made->realm($realm);
            foreach ($scopes as $scope) {
                $made = $made->scope($scope);
            }
            $made = $resource === null ? $made : $made->resource(new ProtectedResource($resource));
            $made = $fault === null ? $made : $made->fault(BearerFault::from($fault));
            $made = $refused === null ? $made : $made->refused(self::refusedFor($refused));
            $header = $made->header();

            return ['status' => $made->status, 'header' => $header];
        };
    }

    /**
     * A refusal of the kind `kind`, as an API's check makes one: of a token its issuer says
     * expired, or of one that lacks a scope.
     */
    private static function refusedFor(string $kind): Refused
    {
        $api = new Introspector(self::INTROSPECTED, Client::basic('notes-api', Secret::of('s3cr3t')));
        $said = match ($kind) {
            'expired' => '{"active":true,"exp":1767225000}',
            'insufficient_scope' => '{"active":true,"scope":"notes:read"}',
            default => throw new RuntimeException("no refusal {$kind}"),
        };
        $client = Scripted::answering(Method::Post, self::INTROSPECTED, new Response(200, null, $said));
        try {
            $api->check($client, Secret::of('opaque'), self::at('2026-01-01T00:00:00Z'))->granted(['notes:write']);
        } catch (Refused $refused) {
            return $refused;
        }
        throw new RuntimeException("{$kind} is not refused");
    }
}
