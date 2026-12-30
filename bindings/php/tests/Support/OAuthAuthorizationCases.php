<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use Closure;
use Lunarlight\OAuth\Authorization;
use Lunarlight\OAuth\State;
use Lunarlight\OAuth\Verifier;
use Lunarlight\Secret\Secret;
use RuntimeException;

/**
 * The cases of `vectors/oauth/` of a browser's authorization: PKCE, the URL it is sent to, and the
 * callback it comes back by. OAuthVectorsTest answers each by it, with the helpers it shares with
 * the other families.
 */
trait OAuthAuthorizationCases
{
    /** @return Closure(): array<string, string> */
    private static function pkce(Input $input): Closure
    {
        $bytes = $input->has('bytes') ? pack('C*', ...array_map(self::byte(...), $input->list('bytes'))) : null;
        $text = $input->maybe('verifier');

        return static function () use ($bytes, $text): array {
            $verifier = $bytes === null ? new Verifier(Secret::of((string) $text)) : Verifier::fromBytes($bytes);

            return ['verifier' => $verifier->secret()->expose(), 'challenge' => $verifier->challenge()];
        };
    }

    /** @return Closure(): string */
    private static function authorization(Input $input): Closure
    {
        [$clientId, $state, $verifier] = [$input->text('client_id'), $input->text('state'), $input->text('verifier')];
        [$redirect, $scope] = [$input->maybe('redirect_uri'), $input->maybe('scope')];
        $with = array_map(self::pair(...), $input->list('with'));
        [$allowing, $endpoint] = [self::allowingHttp($input), $input->text('endpoint')];

        $made = [$clientId, $state, $verifier, $redirect, $scope];

        return static function () use ($made, $with, $allowing, $endpoint): string {
            [$clientId, $state, $verifier, $redirect, $scope] = $made;
            $authorization = new Authorization(
                $clientId,
                new State(Secret::of($state)),
                new Verifier(Secret::of($verifier)),
            );
            $authorization = $redirect === null ? $authorization : $authorization->redirectUri($redirect);
            $authorization = $scope === null ? $authorization : $authorization->scope($scope);
            foreach ($with as [$name, $value]) {
                $authorization = $authorization->with($name, $value);
            }
            $authorization = $allowing ? $authorization->allowingHttp() : $authorization;

            return $authorization->url($endpoint)->expose();
        };
    }

    /** @return Closure(): string */
    private static function cameBack(Input $input): Closure
    {
        [$url, $state, $issuer] = [$input->text('url'), $input->text('state'), $input->maybe('issuer')];

        return static fn(): string => Authorization::callback($url, new State(Secret::of($state)), $issuer)->expose();
    }

    /** `value` as a byte of `bytes`, which a vector writes as a number. */
    private static function byte(mixed $value): int
    {
        return \is_int($value) ? $value : throw new RuntimeException('a byte is a number');
    }
}
