<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Tests;

use DateTimeImmutable;
use Lunarlight\Secret\Secret;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\Vector;
use Lunarlight\Webhook\Key;
use Lunarlight\Webhook\PrivateKey;
use Lunarlight\Webhook\Scheme;
use Lunarlight\Webhook\Sent;
use Lunarlight\Webhook\Signer;
use Lunarlight\Webhook\Unsigned;
use Lunarlight\Webhook\UnsignedReason;
use Lunarlight\Webhook\Vendor;
use Lunarlight\Webhook\Verifier;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * The sending side, held by the vectors that verify: every delivery a vector accepts as signed is
 * signed again, with each of its keys, at the time it carries, and the headers that come out are
 * verified as the vector's own were, to the same answer. For the two schemes signed with Ed25519,
 * whose vectors hold public keys alone, it is signed with the key of the first example of RFC
 * 8032, and verified with its public half.
 */
final class SignedVectorsTest extends TestCase
{
    /** The secret key and the public key of RFC 8032's first example. */
    private const string SEED = '9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60';

    private const string PUBLIC = 'd75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a';

    /** The schemes signed with Ed25519, whose vectors hold public keys. */
    private const array ED25519 = [Vendor::Discord, Vendor::StandardWebhooksAsymmetric];

    /** RFC 8032's first key, as the PEM of its PKCS#8. */
    public static function pem(): string
    {
        $der = hex2bin('302e020100300506032b657004220420' . self::SEED);
        self::assertIsString($der);

        return "-----BEGIN PRIVATE KEY-----\n" . base64_encode($der) . "\n-----END PRIVATE KEY-----\n";
    }

    /** @return array<string, array{string}> every vector a key signs */
    public static function signed(): array
    {
        $signed = [];
        foreach (Vector::paths('webhook') as $case => [$path]) {
            $vector = Vector::read($path);
            $input = $vector->input;
            $expect = $vector->expect;
            $ok = \is_object($expect) ? ($expect->ok ?? null) : null;
            $proof = \is_object($ok) ? ($ok->proof ?? null) : null;
            if ($proof === 'signed' && !$input->has('openid') && !$input->has('id_token')) {
                $signed[$case] = [$path];
            }
        }

        return $signed;
    }

    #[DataProvider('signed')]
    public function testEverySignedDeliveryIsSignedAgainToTheSameAnswer(string $path): void
    {
        $vector = Vector::read($path);
        $again = self::again($vector->input);
        self::assertNotSame([], $again, 'no key signs it');
        foreach ($again as [$headers, $keys]) {
            $verified = self::verifier($vector->input, $keys)->verify(
                $headers,
                self::body($vector->input),
                self::sent($vector->input),
                new DateTimeImmutable($vector->input->text('now')),
            );
            self::assertSame(
                Vector::json($vector->expect),
                Vector::json(['ok' => ['proof' => $verified->proof->value, 'id' => $verified->id]]),
            );
        }
    }

    public function testEveryVendorThatSignsIsSignedByAVectorAsItCarriesIt(): void
    {
        $signed = [];
        $reproduced = [];
        foreach (self::signed() as [$path]) {
            $input = Vector::read($path)->input;
            $name = self::scheme($input)->name;
            $carried = self::headers($input);
            foreach (self::again($input) as [$headers]) {
                $signed[$name] = true;
                $same = true;
                foreach ($headers as $header => $value) {
                    $same = $same && \in_array($value, $carried[strtolower($header)] ?? [], true);
                }
                if ($same) {
                    $reproduced[$name] = true;
                }
            }
        }
        foreach (Vendor::cases() as $vendor) {
            try {
                new Signer($vendor, Secret::of('x'))->sign('', new DateTimeImmutable('@0'));
            } catch (Unsigned $unsigned) {
                if ($unsigned->reason === UnsignedReason::Presented) {
                    continue;
                }
            }
            self::assertArrayHasKey($vendor->value, $signed, "{$vendor->value} is signed by no vector");
            if (!\in_array($vendor, self::ED25519, true)) {
                self::assertArrayHasKey(
                    $vendor->value,
                    $reproduced,
                    "{$vendor->value} is signed as no vector carries it",
                );
            }
        }
    }

    /**
     * The delivery of `input` signed again, each time with the keys it is to be verified with.
     *
     * @return list<array{array<string, string>, list<Key>}>
     */
    private static function again(Input $input): array
    {
        $carried = self::headers($input);
        $scheme = self::scheme($input);
        $at = self::signedAt($carried) ?? new DateTimeImmutable($input->text('now'));
        $id = $carried['webhook-id'][0] ?? null;
        $body = self::body($input);
        $sent = self::sent($input);
        $vendor = Vendor::tryFrom($scheme->name);
        if ($vendor !== null && \in_array($vendor, self::ED25519, true)) {
            $keyId = null;
            foreach ($input->objects('keys') as $key) {
                $keyId ??= $key->maybe('id');
            }
            $bytes = hex2bin(self::PUBLIC);
            self::assertIsString($bytes);
            $public = $vendor === Vendor::Discord ? self::PUBLIC : 'whpk_' . base64_encode($bytes);
            $signer = new Signer($scheme, new PrivateKey(Secret::of(self::pem()), $keyId));

            return [[$signer->sign($body, $at, $id, $sent), [new Key(Secret::of($public), $keyId)]]];
        }
        $keys = self::keys($input);
        $again = [];
        foreach ($keys as $key) {
            try {
                $again[] = [new Signer($scheme, $key)->sign($body, $at, $id, $sent), $keys];
            } catch (Unsigned $unsigned) {
                self::assertSame(UnsignedReason::UnusableKey, $unsigned->reason);
            }
        }

        return $again;
    }

    /** @param list<Key> $keys */
    private static function verifier(Input $input, array $keys): Verifier
    {
        return new Verifier(self::scheme($input), ...$keys);
    }

    private static function scheme(Input $input): Scheme
    {
        $vendor = $input->maybe('vendor');

        return $vendor === null ? VectorsTest::own($input->object('scheme')) : Vendor::from($vendor)->scheme();
    }

    /** @return list<Key> */
    private static function keys(Input $input): array
    {
        return array_map(
            static fn(Input $key): Key => new Key(Secret::of($key->text('secret')), $key->maybe('id')),
            $input->objects('keys'),
        );
    }

    /** @return array<string, list<string>> each header's values, by its name in lower case */
    private static function headers(Input $input): array
    {
        $headers = [];
        foreach ($input->list('headers') as $header) {
            self::assertIsArray($header);
            [$name, $value] = $header;
            self::assertIsString($name);
            self::assertIsString($value);
            $headers[strtolower($name)][] = $value;
        }

        return $headers;
    }

    private static function body(Input $input): string
    {
        $body = $input->maybe('body') ?? base64_decode($input->maybe('body_base64') ?? '', true);
        self::assertIsString($body);

        return $body;
    }

    private static function sent(Input $input): ?Sent
    {
        $method = $input->maybe('method');
        $url = $input->maybe('url');

        return $method === null || $url === null ? null : new Sent($method, $url);
    }

    /**
     * The time a delivery's headers carry, as Unix seconds or, where it is too large to be seconds,
     * milliseconds: in a header of its own, as a `t=` entry, or before a `;`.
     *
     * @param array<string, list<string>> $carried
     */
    private static function signedAt(array $carried): ?DateTimeImmutable
    {
        $digits = static fn(?string $text): ?int => $text !== null && preg_match('/^[0-9]+$/D', $text) === 1
            ? (int) $text
            : null;
        foreach ($carried as $name => $values) {
            foreach ($values as $value) {
                $found = null;
                if (str_contains($name, 'timestamp')) {
                    $found = $digits($value);
                } else {
                    foreach (explode(',', $value) as $entry) {
                        $entry = trim($entry);
                        $found ??= str_starts_with($entry, 't=') ? $digits(substr($entry, 2)) : null;
                    }
                    $found ??= str_contains($value, ';') ? $digits(explode(';', $value)[0]) : null;
                }
                if ($found !== null) {
                    $seconds = $found > 100_000_000_000 ? intdiv($found, 1000) : $found;
                    $millis = $found > 100_000_000_000 ? $found % 1000 : 0;

                    return new DateTimeImmutable(\sprintf('@%d.%03d', $seconds, $millis));
                }
            }
        }

        return null;
    }
}
