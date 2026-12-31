<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use Closure;
use DateTimeImmutable;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\Jwk;
use Lunarlight\Crypto\Limits;
use Lunarlight\Http\Method;
use Lunarlight\Http\Response;
use Lunarlight\OAuth\Assertion;
use Lunarlight\OAuth\Metadata;
use Lunarlight\OAuth\OAuthError;
use Lunarlight\OAuth\ProviderKeys;
use Lunarlight\OAuth\ProviderMetadata;
use RuntimeException;

/**
 * The cases of `vectors/oauth/` of keeping and keys: an issuer's metadata kept, a provider's keys,
 * and the assertion a client signs.
 * OAuthVectorsTest answers each by it, with the helpers it shares with the other families.
 */
trait OAuthKeyCases
{
    /** The issuer of a provider's keys in `keys/`. */
    private const string ISSUER = 'https://id.example';

    /** @return Closure(): list<array<string, mixed>> */
    private static function keys(Input $input): Closure
    {
        $jwksUri = $input->has('jwks_uri') ? $input->maybe('jwks_uri') : self::ISSUER . '/keys';
        $settings = [];
        foreach (
            [
                'least' => static fn(ProviderKeys $keys, int $seconds): ProviderKeys => $keys->least($seconds),
                'most' => static fn(ProviderKeys $keys, int $seconds): ProviderKeys => $keys->most($seconds),
                'last' => static fn(ProviderKeys $keys, int $seconds): ProviderKeys => $keys->last($seconds),
                'between' => static fn(ProviderKeys $keys, int $seconds): ProviderKeys => $keys->between($seconds),
            ] as $name => $setting
        ) {
            if ($input->has($name)) {
                $settings[] = [$setting, $input->number($name)];
            }
        }
        $bytes = $input->has('most_bytes') ? $input->number('most_bytes') : null;
        $count = $input->has('most_keys') ? $input->number('most_keys') : null;
        $steps = array_map(
            static fn(Input $step): array => [
                $step->text('at'),
                $step->text('alg'),
                $step->maybe('kid'),
                self::answering($step),
            ],
            $input->objects('steps'),
        );

        return static function () use ($jwksUri, $settings, $bytes, $count, $steps): array {
            $document = json_encode(
                ['issuer' => self::ISSUER, 'jwks_uri' => $jwksUri],
                JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES,
            );
            $keys = new ProviderKeys(Metadata::readAllowingHttp(new Response(200, null, $document), self::ISSUER));
            foreach ($settings as [$setting, $seconds]) {
                $keys = $setting($keys, $seconds);
            }
            $limits = new Limits();
            $limits = $bytes === null ? $limits : $limits->bytes($bytes);
            $keys = $keys->limits($count === null ? $limits : $limits->keys($count));
            $answers = [];
            foreach ($steps as [$at, $alg, $kid, $answer]) {
                $client = self::service($answer, Method::Get, $keys->jwksUri);
                $algorithm = Algorithm::fromJws($alg) ?? throw new RuntimeException("no algorithm {$alg}");
                try {
                    $only = $keys->key($client, $algorithm, $kid, self::at($at))->only();
                    $key = json_decode((string) $only?->toPublicJson(), flags: JSON_THROW_ON_ERROR);
                    $answers[] = ['asked' => $client->asked(), 'key' => $key];
                } catch (OAuthError $error) {
                    $answers[] = ['asked' => $client->asked(), 'failed' => $error->kind()];
                }
            }

            return $answers;
        };
    }

    /** @return Closure(): list<array<string, mixed>> */
    private static function discoveryKept(Input $input): Closure
    {
        // Each setting the case names, in the order the crate's own runner sets them.
        $settings = [];
        if ($input->has('least')) {
            $least = $input->number('least');
            $settings[] = static fn(ProviderMetadata $kept): ProviderMetadata => $kept->least($least);
        }
        if ($input->has('most')) {
            $most = $input->number('most');
            $settings[] = static fn(ProviderMetadata $kept): ProviderMetadata => $kept->most($most);
        }
        if ($input->has('last')) {
            $last = $input->number('last');
            $settings[] = static fn(ProviderMetadata $kept): ProviderMetadata => $kept->last($last);
        }
        if ($input->has('between')) {
            $between = $input->number('between');
            $settings[] = static fn(ProviderMetadata $kept): ProviderMetadata => $kept->between($between);
        }
        $steps = array_map(
            static fn(Input $step): array => [$step->text('at'), self::answering($step)],
            $input->objects('steps'),
        );

        return static function () use ($settings, $steps): array {
            $kept = new ProviderMetadata(self::ISSUER);
            foreach ($settings as $set) {
                $kept = $set($kept);
            }
            $answers = [];
            foreach ($steps as [$at, $answer]) {
                $client = self::service($answer, Method::Get, $kept->url);
                try {
                    $metadata = $kept->metadata($client, self::at($at));
                    $answers[] = ['asked' => $client->asked(), 'token_endpoint' => $metadata->tokenEndpoint];
                } catch (OAuthError $error) {
                    $answers[] = ['asked' => $client->asked(), 'failed' => $error->kind()];
                }
            }

            return $answers;
        };
    }

    /** @return Closure(): array<string, string> */
    private static function assertion(Input $input): Closure
    {
        $made = [
            $input->text('issuer'),
            $input->text('subject'),
            $input->text('audience'),
            new DateTimeImmutable($input->text('issued')),
            $input->number('lasts'),
        ];
        [$id, $keyId] = [$input->maybe('id'), $input->maybe('key_id')];
        $claims = array_map(self::pair(...), $input->list('claims'));
        $order = $input->has('order') ? $input->texts('order') : null;
        $algorithm = $input->text('algorithm');
        $key = $input->has('key')
            ? json_encode($input->any('key'), JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES)
            : null;

        return static function () use ($made, $id, $keyId, $claims, $order, $algorithm, $key): array {
            $assertion = new Assertion(...$made);
            $assertion = $id === null ? $assertion : $assertion->id($id);
            $assertion = $keyId === null ? $assertion : $assertion->keyId($keyId);
            foreach ($claims as [$name, $value]) {
                $assertion = $assertion->claim($name, $value);
            }
            $assertion = $order === null ? $assertion : $assertion->order($order);
            $signing = Algorithm::fromJws($algorithm) ?? throw new RuntimeException("no algorithm {$algorithm}");
            $signingInput = $assertion->signingInput($signing);
            if ($key === null) {
                return ['signing_input' => $signingInput];
            }
            $signer = Jwk::read($key)->signing() ?? throw new RuntimeException('the key signs');

            return ['signing_input' => $signingInput, 'assertion' => $assertion->sign($signing, $signer)->expose()];
        };
    }
}
