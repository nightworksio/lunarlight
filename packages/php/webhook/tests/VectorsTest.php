<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Tests;

use DateTimeImmutable;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\JwkSet;
use Lunarlight\Secret\Secret;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\Vector;
use Lunarlight\Tools\VectorsTestCase;
use Lunarlight\Webhook\Encoding;
use Lunarlight\Webhook\Hash;
use Lunarlight\Webhook\IdTokenRules;
use Lunarlight\Webhook\Key;
use Lunarlight\Webhook\OpenId;
use Lunarlight\Webhook\Refused;
use Lunarlight\Webhook\Scheme;
use Lunarlight\Webhook\Sent;
use Lunarlight\Webhook\Vendor;
use Lunarlight\Webhook\Verified;
use Lunarlight\Webhook\Verifier;
use RuntimeException;

/**
 * What an input holds is in `vectors/webhook/README.md`.
 *
 * The ID tokens of `id-token/` are passed over, and so is every case whose answer names which time
 * is not accepted, or a critical header or an unfit key, of a token pushed by Google: the crate
 * tells those apart, and this package's own code does not. The extension answers every one of
 * them, in `bindings/php/tests/WebhookVectorsTest.php`.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'webhook';

    /** The cases passed over, by the start of their paths. */
    protected const array PASSED_OVER = [
        'id-token/',
        'google-pubsub/critical-extension',
        'google-pubsub/expi',
        'google-pubsub/issued-',
        'google-pubsub/key-for-',
        'google-pubsub/no-expiry',
        'calendly/past-the-tolerance',
        'calendly/too-far-ahead',
        'discord/past-the-tolerance',
        'hubspot/past-the-tolerance',
        'mailchimp/past-the-tolerance',
        'mailchimp/too-far-ahead',
        'slack/past-the-tolerance',
        'standard-webhooks/past-the-tolerance',
        'stripe/past-the-tolerance',
        'stripe/too-far-ahead',
        'trengo/past-the-tolerance',
    ];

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
        $body = $input->maybe('body') ?? base64_decode($input->maybe('body_base64') ?? '', true);
        self::assertIsString($body);
        try {
            $verified = match (true) {
                $input->has('id_token') => self::idToken($input->object('id_token'), $now),
                $input->has('openid') => self::openId($input->object('openid'), $headers, $now),
                default => self::signed($input, $headers, $body, $now),
            };
            if ($input->has('id_token') && $input->has('seen')) {
                $verified = $verified->once(new FakeSeen(...$input->texts('seen')), $now);
            }
        } catch (Refused $refused) {
            return ['error' => $refused->reason->value];
        }

        return ['ok' => ['proof' => $verified->proof->value, 'id' => $verified->id]];
    }

    /** @param array<string, list<string>> $headers */
    private static function signed(Input $input, array $headers, string $body, DateTimeImmutable $now): Verified
    {
        $keys = array_map(
            static fn(Input $key): Key => new Key(Secret::of($key->text('secret')), $key->maybe('id')),
            $input->objects('keys'),
        );
        $method = $input->maybe('method');
        $url = $input->maybe('url');
        $sent = $method === null || $url === null ? null : new Sent($method, $url);
        $seen = $input->has('seen') ? new FakeSeen(...$input->texts('seen')) : null;
        $vendor = $input->maybe('vendor');
        $scheme = $vendor === null ? self::own($input->object('scheme')) : Vendor::from($vendor);
        $verifier = new Verifier($scheme, ...$keys);
        $verified = $verifier->verify($headers, $body, $sent, $now);

        return $seen === null ? $verified : $verified->once($seen, $now);
    }

    /** @param array<string, list<string>> $headers */
    private static function openId(Input $given, array $headers, DateTimeImmutable $now): Verified
    {
        $expected = OpenId::google($given->text('audience'), $given->text('email'));

        return $expected->verify($headers, self::keys($given), $now);
    }

    /** The ID token an input presents, held to the rules it states. */
    private static function idToken(Input $given, DateTimeImmutable $now): Verified
    {
        $seconds = static fn(string $name): ?int => $given->has($name) ? $given->number($name) : null;
        $claims = [];
        foreach ((array) ($given->any('claims') ?? []) as $name => $pattern) {
            self::assertIsString($pattern);
            $claims[(string) $name] = $pattern;
        }
        $rules = new IdTokenRules(
            $given->texts('issuers'),
            $given->texts('audiences'),
            party: $given->maybe('party'),
            nonce: $given->maybe('nonce'),
            algorithms: $given->has('algorithms')
                ? array_map(
                    static fn(string $name): Algorithm => Algorithm::fromJws($name)
                        ?? throw new RuntimeException("no algorithm is named {$name}"),
                    $given->texts('algorithms'),
                )
                : IdTokenRules::ALGORITHMS,
            leeway: $seconds('leeway') ?? 60,
            maxAge: $seconds('max_age'),
            lifetime: $seconds('lifetime'),
            claims: $claims,
        );

        return $rules->check($given->text('token'), self::keys($given), $now)->verified;
    }

    /**
     * The issuer's keys an input holds, as the package reads them for a token.
     *
     * @throws Refused
     */
    private static function keys(Input $given): JwkSet
    {
        return OpenId::keys(Vector::json($given->any('jwks')));
    }

    public static function own(Input $scheme): Scheme
    {
        $header = $scheme->text('header');

        return match ($scheme->text('kind')) {
            'body' => Scheme::body(
                $header,
                $scheme->text('prefix'),
                Hash::from($scheme->text('hash')),
                Encoding::from($scheme->text('encoding')),
            ),
            'stamped' => $scheme->has('label')
                ? Scheme::stamped($header, $scheme->text('label'))
                : Scheme::stamped($header),
            'token' => Scheme::token($header),
            default => self::fail('that is no scheme'),
        };
    }
}
