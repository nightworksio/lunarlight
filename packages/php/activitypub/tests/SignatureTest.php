<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\Tests;

use Closure;
use Lunarlight\ActivityPub\ActivityPubError;
use Lunarlight\ActivityPub\ActorKey;
use Lunarlight\ActivityPub\Claimed;
use Lunarlight\ActivityPub\Ids;
use Lunarlight\ActivityPub\Internal\Digest;
use Lunarlight\ActivityPub\Presented;
use Lunarlight\ActivityPub\Rules;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * The `Signature` header of the Cavage draft as the inbox reads it, held to what it demands, and the
 * string it signs; and the `Digest` header beside it. The Rust crate reads them in
 * lunarlight-signature, whose vectors hold the same refusals.
 */
final class SignatureTest extends TestCase
{
    private const string KEY = 'keyId="https://a.example/ana#main-key"';

    /** 2027-01-15T08:00:00Z, in seconds. */
    private const int NOW = 1_800_000_000;

    private const string PEM = "-----BEGIN PUBLIC KEY-----\nMCowBQYDK2VwAyEA11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=\n-----END PUBLIC KEY-----\n";

    /** The kind of the refusal `run` meets, or `ok` where it meets none. */
    private static function kind(Closure $run): string
    {
        try {
            $run();
        } catch (ActivityPubError $refused) {
            return $refused->kind;
        }

        return 'ok';
    }

    /**
     * A request's headers, with `signature` as its `Signature` header.
     *
     * @return list<array{string, string}>
     */
    private static function headers(string ...$signatures): array
    {
        $headers = [['Host', 'inbox.example'], ['Date', 'Fri, 15 Jan 2027 08:00:00 GMT']];
        foreach ($signatures as $signature) {
            $headers[] = ['Signature', $signature];
        }

        return $headers;
    }

    private static function found(string $signature): Presented
    {
        return Presented::find(self::headers($signature), Presented::MOST, Presented::MOST_COVERED);
    }

    /** @return iterable<string, array{list<string>, string}> */
    public static function unread(): iterable
    {
        $signed = self::KEY . ',signature="AAEC"';
        yield 'two headers' => [[$signed, $signed], 'malformed'];
        yield 'an empty key id' => [['keyId="",signature="AAEC"'], 'malformed'];
        yield 'an empty signature' => [[self::KEY . ',signature=""'], 'malformed'];
        yield 'an algorithm no one knows' => [[self::KEY . ',algorithm="rsa-sha1",signature="AAEC"'], 'algorithm'];
        yield 'more names than are read' => [[self::KEY . ',headers="' . implode(' ', array_fill(0, 17, 'host')) . '",signature="AAEC"'], 'too_many'];
        yield 'no names' => [[self::KEY . ',headers="",signature="AAEC"'], 'nothing'];
        yield 'a created that is no time' => [[self::KEY . ',created=soon,signature="AAEC"'], 'malformed'];
        yield 'a parameter without a value' => [[self::KEY . ',created,signature="AAEC"'], 'malformed'];
        yield 'a name that is no token' => [['key Id="k",signature="AAEC"'], 'malformed'];
        yield 'a quote left open' => [['signature="AAEC",keyId="k'], 'malformed'];
        yield 'a bare value with a quote in it' => [[self::KEY . ',created=1"8,signature="AAEC"'], 'malformed'];
        yield 'a bare value that is empty' => [[self::KEY . ',created=,signature="AAEC"'], 'malformed'];
        yield 'parameters apart by space' => [[self::KEY . ' signature="AAEC"'], 'malformed'];
        yield 'a header of space' => [[' '], 'malformed'];
        yield 'a name in parentheses no one knows' => [[self::KEY . ',headers="(request-target) (method)",signature="AAEC"'], 'component'];
        yield "a name that is no header's" => [[self::KEY . ',headers="ho@st",signature="AAEC"'], 'malformed'];
    }

    /** @param list<string> $signatures */
    #[DataProvider('unread')]
    public function testASignatureHeaderThatCannotBeReadIsRefused(array $signatures, string $kind): void
    {
        self::assertSame($kind, self::kind(static fn() => Presented::find(self::headers(...$signatures), Presented::MOST, Presented::MOST_COVERED)));
    }

    public function testATimeIsReadBareOrQuotedAndSignedAsWritten(): void
    {
        $presented = self::found(self::KEY . ',algorithm="hs2019",created=1800000000.5,expires="1800000300",headers="(request-target) (created) (expires) host",signature="AAEC"');
        self::assertSame(
            "(request-target): post /inbox?page=2\n(created): 1800000000.5\n(expires): 1800000300\nhost: inbox.example",
            $presented->signingString('POST', 'https://inbox.example/inbox?page=2', self::headers()),
        );
        self::assertSame('ok', self::kind(static fn() => $presented->meets(['host'], 60_000, self::headers(), self::NOW * 1000)));
    }

    /** @return iterable<string, array{string, int, string}> */
    public static function demanded(): iterable
    {
        $created = self::KEY . ',algorithm="hs2019",created=%d,expires=%d,headers="(created) (expires) host",signature="AAEC"';
        yield 'made later than now' => [\sprintf($created, self::NOW + 61, self::NOW + 300), self::NOW, 'early'];
        yield 'made within the skew of now' => [\sprintf($created, self::NOW + 60, self::NOW + 300), self::NOW, 'ok'];
        yield 'expired' => [\sprintf($created, self::NOW - 300, self::NOW - 61), self::NOW, 'expired'];
        yield 'expired within the skew' => [\sprintf($created, self::NOW - 60, self::NOW - 60), self::NOW, 'ok'];
        yield 'dated by nothing' => [self::KEY . ',headers="host",signature="AAEC"', self::NOW, 'undated'];
        yield 'dated by its Date' => [self::KEY . ',headers="host date",signature="AAEC"', self::NOW + 60, 'ok'];
        yield 'dated too long ago' => [self::KEY . ',headers="host date",signature="AAEC"', self::NOW + 61, 'stale'];
        yield 'not covering what is demanded' => [self::KEY . ',headers="date",signature="AAEC"', self::NOW, 'uncovered'];
    }

    #[DataProvider('demanded')]
    public function testASignatureIsHeldToWhatIsDemandedAtNow(string $signature, int $now, string $kind): void
    {
        $presented = self::found($signature);
        self::assertSame($kind, self::kind(static fn() => $presented->meets(['host'], 60_000, self::headers(), $now * 1000)));
    }

    /** @return iterable<string, array{string, string, list<array{string, string}>, string}> */
    public static function unsigned(): iterable
    {
        $headers = self::headers();
        yield 'its own times under an older name' => [self::KEY . ',algorithm="rsa-sha256",created=1800000000,headers="(created)",signature="AAEC"', 'https://inbox.example/', $headers, 'legacy'];
        yield 'a created covered and not given' => [self::KEY . ',headers="(created)",signature="AAEC"', 'https://inbox.example/', $headers, 'missing'];
        yield 'an expires covered and not given' => [self::KEY . ',headers="(expires)",signature="AAEC"', 'https://inbox.example/', $headers, 'missing'];
        yield 'a header not sent' => [self::KEY . ',headers="digest",signature="AAEC"', 'https://inbox.example/', $headers, 'missing'];
        yield 'a line break in a value' => [self::KEY . ',headers="x-a",signature="AAEC"', 'https://inbox.example/', [['X-A', "a\nb"]], 'broken'];
        yield 'a target that is only a path' => [self::KEY . ',headers="(request-target)",signature="AAEC"', '/inbox', $headers, 'target'];
        yield 'a target with user information' => [self::KEY . ',headers="(request-target)",signature="AAEC"', 'https://ana@inbox.example/', $headers, 'target'];
        yield 'a target with a port that is no number' => [self::KEY . ',headers="(request-target)",signature="AAEC"', 'https://inbox.example:x/', $headers, 'target'];
    }

    /** @param list<array{string, string}> $headers */
    #[DataProvider('unsigned')]
    public function testWhatCannotBeSignedIsRefused(string $signature, string $target, array $headers, string $kind): void
    {
        $presented = self::found($signature);
        self::assertSame($kind, self::kind(static fn() => $presented->signingString('POST', $target, $headers)));
    }

    public function testAStringOfNothingIsRefused(): void
    {
        self::assertSame('nothing', self::kind(static fn() => Presented::stringOf([], null, 'POST', 'https://inbox.example/', [])));
        self::assertSame("x-a: a b, c\n(request-target): get /", Presented::stringOf(['x-a', '(request-target)'], null, 'GET', 'https://inbox.example', [['X-A', " a\n\tb "], ['x-a', 'c']]));
    }

    public function testADigestThatCannotBeReadIsRefused(): void
    {
        $body = 'a body';
        $right = 'SHA-256=' . base64_encode(hash('sha256', $body, true));
        self::assertNull(Digest::check($right, $body, 1024));
        self::assertSame('digest_too_long', Digest::check($right, $body, \strlen($right) - 1));
        self::assertSame('digest_malformed', Digest::check("{$right}, SHA-512", $body, 1024));
        self::assertSame('digest_malformed', Digest::check('SHA-256=!', $body, 1024));
        self::assertSame('digest_unknown', Digest::check('MD5=AAEC', $body, 1024));
    }

    public function testAKeyOfAnActorReadsItsPemAndAClaimedKeyAsksForItsOwner(): void
    {
        $key = new ActorKey('https://a.example/ana#main-key', 'https://a.example/ana', self::PEM);
        self::assertSame('ed25519', $key->publicKey()->kind());
        $claimed = new Claimed('https://a.example/keys/1', 'https://a.example/ana', $key->publicKey());
        self::assertSame(Ids::documentOf('https://a.example/ana'), $claimed->fetch(new Rules(), 'tester/1.0')->url);
    }
}
