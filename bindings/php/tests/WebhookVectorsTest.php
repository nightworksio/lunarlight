<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use DateTimeImmutable;
use Lunarlight\Native\Webhook\IdTokenRules;
use Lunarlight\Native\Webhook\Jwks;
use Lunarlight\Native\Webhook\Key;
use Lunarlight\Native\Webhook\OpenId;
use Lunarlight\Native\Webhook\Scheme;
use Lunarlight\Native\Webhook\Sent;
use Lunarlight\Native\Webhook\Verified;
use Lunarlight\Native\Webhook\Verifier;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\Vector;
use Lunarlight\Tools\VectorsTestCase;
use Lunarlight\Webhook\Refused;
use Lunarlight\Webhook\Tests\FakeSeen;
use RuntimeException;

/**
 * Every vector under `vectors/webhook/`, answered by the extension's classes as the crate's own
 * runner answers it, the ID tokens of `id-token/` among them: the package's own code passes those
 * over, and the cases whose answer names which time is not accepted, a critical header or an unfit
 * key, which the extension alone tells apart. What an input holds is in `vectors/webhook/README.md`.
 */
final class WebhookVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'webhook';

    protected function answer(Input $input): array
    {
        $headers = [];
        foreach ($input->list('headers') as $header) {
            self::assertIsArray($header);
            [$name, $value] = $header;
            self::assertIsString($name);
            self::assertIsString($value);
            // A list is handed over as it was read, so a U+0000 in a header is still what
            // stands for it.
            $headers[$name][] = str_replace(Vector::NUL, "\0", $value);
        }
        $now = new DateTimeImmutable($input->text('now'));
        // A token is read without the body it came with, which is read all the same.
        $body = $input->maybe('body') ?? base64_decode($input->maybe('body_base64') ?? '', true);
        self::assertIsString($body);
        try {
            $verified = match (true) {
                $input->has('id_token') => self::idToken($input->object('id_token'), $now),
                $input->has('openid') => self::openId($input->object('openid'), $headers, $now),
                default => self::signed($input, $headers, $body, $now),
            };
            if ($input->has('seen')) {
                $verified = $verified->once(new FakeSeen(...$input->texts('seen')), $now);
            }
        } catch (Refused $refused) {
            $timing = $refused->timing === null ? [] : ['timing' => $refused->timing->value];

            return ['error' => $refused->reason->value, ...$timing];
        }

        return ['ok' => ['proof' => $verified->proof->value, 'id' => $verified->id]];
    }

    /** @param array<string, list<string>> $headers */
    private static function signed(Input $input, array $headers, string $body, DateTimeImmutable $now): Verified
    {
        $keys = array_map(
            static fn(Input $key): Key => new Key($key->text('secret'), $key->maybe('id')),
            $input->objects('keys'),
        );
        $method = $input->maybe('method');
        $url = $input->maybe('url');
        $sent = $method === null || $url === null ? null : new Sent($method, $url);
        $vendor = $input->maybe('vendor');
        $scheme = $vendor === null ? self::scheme($input->object('scheme')) : Scheme::vendor($vendor);

        return new Verifier($scheme, ...$keys)->verify($headers, $body, $sent, $now);
    }

    private static function scheme(Input $scheme): Scheme
    {
        $header = $scheme->text('header');

        return match ($scheme->text('kind')) {
            'body' => Scheme::body($header, $scheme->text('prefix'), $scheme->text('hash'), $scheme->text('encoding')),
            'stamped' => Scheme::stamped($header, $scheme->maybe('label') ?? 'v1'),
            'token' => Scheme::token($header),
            default => throw new RuntimeException('that is no scheme'),
        };
    }

    /** @param array<string, list<string>> $headers */
    private static function openId(Input $given, array $headers, DateTimeImmutable $now): Verified
    {
        // Made before the keys are read, which may refuse them before the token is asked about.
        $expected = OpenId::google($given->text('audience'), $given->text('email'));

        return $expected->verify($headers, Jwks::read(Vector::json($given->any('jwks'))), $now);
    }

    /**
     * The ID token an input presents, held to the rules it states: screened first with no key
     * where the input says `screen`, and refused by the screen where it would be.
     */
    private static function idToken(Input $given, DateTimeImmutable $now): Verified
    {
        $within = [];
        foreach (['leeway' => 'leeway', 'max_age' => 'maxAge', 'lifetime' => 'lifetime'] as $name => $as) {
            $within[$as] = $given->has($name) ? $given->number($name) : null;
        }
        $within['fewestRsaBits'] = $given->has('fewest_rsa_bits') ? $given->number('fewest_rsa_bits') : null;
        $within['profile'] = $given->maybe('profile');
        $claims = [];
        foreach ((array) ($given->any('claims') ?? []) as $name => $pattern) {
            self::assertIsString($pattern);
            $claims[(string) $name] = $pattern;
        }
        $rules = new IdTokenRules(
            $given->texts('issuers'),
            $given->texts('audiences'),
            $given->maybe('party'),
            $given->maybe('nonce'),
            $given->has('algorithms') ? $given->texts('algorithms') : ['RS256', 'EdDSA'],
            $within,
            $claims,
        );
        $token = $given->text('token');
        // Read before the screen, which may refuse the token before any key is asked for.
        $jwks = Vector::json($given->any('jwks'));
        if ($given->any('screen') === true) {
            $rules->screen($token, $now);
        }
        // Keys that cannot be read are refused as the engine refuses them, as `unusable_key`.
        return $rules->check($token, Jwks::read($jwks), $now)->verified;
    }
}
