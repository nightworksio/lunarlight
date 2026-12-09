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
use PHPUnit\Framework\Attributes\RunInSeparateProcess;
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

    private const string PEM = "-----BEGIN PUBLIC "
        . "KEY-----\nMCowBQYDK2VwAyEA11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=\n-----END PUBLIC KEY-----\n";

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
        yield 'more names than are read' => [
            [self::KEY . ',headers="' . implode(' ', array_fill(0, 17, 'host')) . '",signature="AAEC"'],
            'too_many',
        ];
        yield 'no names' => [[self::KEY . ',headers="",signature="AAEC"'], 'nothing'];
        yield 'a created that is no time' => [[self::KEY . ',created=soon,signature="AAEC"'], 'malformed'];
        yield 'a parameter without a value' => [[self::KEY . ',created,signature="AAEC"'], 'malformed'];
        yield 'a name that is no token' => [['key Id="k",signature="AAEC"'], 'malformed'];
        yield 'a quote left open' => [['signature="AAEC",keyId="k'], 'malformed'];
        yield 'a bare value with a quote in it' => [[self::KEY . ',created=1"8,signature="AAEC"'], 'malformed'];
        yield 'a bare value that is empty' => [[self::KEY . ',created=,signature="AAEC"'], 'malformed'];
        yield 'parameters apart by space' => [[self::KEY . ' signature="AAEC"'], 'malformed'];
        yield 'a header of space' => [[' '], 'malformed'];
        yield 'a name in parentheses no one knows' => [
            [self::KEY . ',headers="(request-target) (method)",signature="AAEC"'],
            'component',
        ];
        yield "a name that is no header's" => [[self::KEY . ',headers="ho@st",signature="AAEC"'], 'malformed'];
    }

    /** @param list<string> $signatures */
    #[DataProvider('unread')]
    public function testASignatureHeaderThatCannotBeReadIsRefused(array $signatures, string $kind): void
    {
        self::assertSame(
            $kind,
            self::kind(
                static fn() => Presented::find(self::headers(...$signatures), Presented::MOST, Presented::MOST_COVERED),
            ),
        );
    }

    public function testATimeIsReadBareOrQuotedAndSignedAsWritten(): void
    {
        $presented = self::found(
            self::KEY
                . ',algorithm="hs2019",created=1800000000.5,expires="1800000300",headers="(request-target) (created) '
                . '(expires) host",signature="AAEC"',
        );
        self::assertSame(
            "(request-target): post /inbox?page=2\n(created): 1800000000.5\n(expires): 1800000300\nhost: inbox.example",
            $presented->signingString('POST', 'https://inbox.example/inbox?page=2', self::headers()),
        );
        self::assertSame(
            'ok',
            self::kind(static fn() => $presented->meets(['host'], 60_000, self::headers(), self::NOW * 1000)),
        );
    }

    /** @return iterable<string, array{string, int, string}> */
    public static function demanded(): iterable
    {
        $created = self::KEY
            . ',algorithm="hs2019",created=%d,expires=%d,headers="(created) (expires) host",signature="AAEC"';
        yield 'made later than now' => [\sprintf($created, self::NOW + 61, self::NOW + 300), self::NOW, 'early'];
        yield 'made within the skew of now' => [\sprintf($created, self::NOW + 60, self::NOW + 300), self::NOW, 'ok'];
        yield 'expired' => [\sprintf($created, self::NOW - 300, self::NOW - 61), self::NOW, 'expired'];
        yield 'expired within the skew' => [\sprintf($created, self::NOW - 60, self::NOW - 60), self::NOW, 'ok'];
        yield 'dated by nothing' => [self::KEY . ',headers="host",signature="AAEC"', self::NOW, 'undated'];
        yield 'dated by its Date' => [self::KEY . ',headers="host date",signature="AAEC"', self::NOW + 60, 'ok'];
        yield 'dated too long ago' => [self::KEY . ',headers="host date",signature="AAEC"', self::NOW + 61, 'stale'];
        yield 'not covering what is demanded' => [
            self::KEY . ',headers="date",signature="AAEC"',
            self::NOW,
            'uncovered',
        ];
    }

    #[DataProvider('demanded')]
    public function testASignatureIsHeldToWhatIsDemandedAtNow(string $signature, int $now, string $kind): void
    {
        $presented = self::found($signature);
        self::assertSame(
            $kind,
            self::kind(static fn() => $presented->meets(['host'], 60_000, self::headers(), $now * 1000)),
        );
    }

    /** @return iterable<string, array{string, string, list<array{string, string}>, string}> */
    public static function unsigned(): iterable
    {
        $headers = self::headers();
        yield 'its own times under an older name' => [
            self::KEY . ',algorithm="rsa-sha256",created=1800000000,headers="(created)",signature="AAEC"',
            'https://inbox.example/',
            $headers,
            'legacy',
        ];
        yield 'a created covered and not given' => [
            self::KEY . ',headers="(created)",signature="AAEC"',
            'https://inbox.example/',
            $headers,
            'missing',
        ];
        yield 'an expires covered and not given' => [
            self::KEY . ',headers="(expires)",signature="AAEC"',
            'https://inbox.example/',
            $headers,
            'missing',
        ];
        yield 'a header not sent' => [
            self::KEY . ',headers="digest",signature="AAEC"',
            'https://inbox.example/',
            $headers,
            'missing',
        ];
        yield 'a line break in a value' => [
            self::KEY . ',headers="x-a",signature="AAEC"',
            'https://inbox.example/',
            [['X-A', "a\nb"]],
            'broken',
        ];
        yield 'a target that is only a path' => [
            self::KEY . ',headers="(request-target)",signature="AAEC"',
            '/inbox',
            $headers,
            'target',
        ];
        yield 'a target with user information' => [
            self::KEY . ',headers="(request-target)",signature="AAEC"',
            'https://ana@inbox.example/',
            $headers,
            'target',
        ];
        yield 'a target with a port that is no number' => [
            self::KEY . ',headers="(request-target)",signature="AAEC"',
            'https://inbox.example:x/',
            $headers,
            'target',
        ];
    }

    /** @param list<array{string, string}> $headers */
    #[DataProvider('unsigned')]
    public function testWhatCannotBeSignedIsRefused(
        string $signature,
        string $target,
        array $headers,
        string $kind,
    ): void {
        $presented = self::found($signature);
        self::assertSame($kind, self::kind(static fn() => $presented->signingString('POST', $target, $headers)));
    }

    public function testAStringOfNothingIsRefused(): void
    {
        self::assertSame(
            'nothing',
            self::kind(static fn() => Presented::stringOf([], null, 'POST', 'https://inbox.example/', [])),
        );
        self::assertSame(
            "x-a: a b, c\n(request-target): get /",
            Presented::stringOf(
                ['x-a', '(request-target)'],
                null,
                'GET',
                'https://inbox.example',
                [['X-A', " a\n\tb "], ['x-a', 'c']],
            ),
        );
    }

    public function testAFoldIsReadFromWhereTheFoldBeforeItEnded(): void
    {
        $string = static fn(string $value): string => Presented::stringOf(
            ['x-a'],
            null,
            'GET',
            'https://inbox.example',
            [['X-A', $value]],
        );
        self::assertSame('x-a: a  b', $string("a\n \n b"));
        self::assertSame('x-a: a  b', $string("a \r\n\t\r\n  b"));
        self::assertSame('x-a: a b', $string("a\n\t\t b"));
        foreach (["a\r b", "a\n \nb", "a\n b\r\nc", "a\r\n \r b"] as $broken) {
            try {
                $string($broken);
                self::fail(json_encode($broken, JSON_THROW_ON_ERROR));
            } catch (ActivityPubError $refused) {
                self::assertSame('broken', $refused->kind);
            }
        }
    }

    /**
     * A long run of space before no line break is read once, also by PCRE without its JIT, which
     * would read it again from each of its characters were a fold tried at every one.
     * A pattern compiled before keeps its JIT, so this has a process of its own.
     */
    #[RunInSeparateProcess]
    public function testALongRunOfSpaceIsUnfoldedOnce(): void
    {
        $run = str_repeat(" \t", 100_000);
        $jit = ini_set('pcre.jit', '0');
        try {
            self::assertSame(
                "x-a: a{$run}b c{$run}d e",
                Presented::stringOf(['x-a'], null, 'GET', 'https://inbox.example', [
                    ['X-A', "a{$run}b{$run}\n c{$run}d\r\n\te"],
                ]),
            );
        } finally {
            ini_set('pcre.jit', (string) $jit);
        }
    }

    /** @return iterable<string, array{string, string}> */
    public static function parameters(): iterable
    {
        $tail = ',signature="AAEC"';
        yield 'space before the header' => [" \t" . self::KEY . $tail, 'ok'];
        yield 'space before an equals sign' => ['keyId ="k"' . $tail, 'ok'];
        yield 'space after an equals sign' => ['keyId= "k"' . $tail, 'ok'];
        yield 'space after a bare value' => [self::KEY . ',created=1800000000 ' . $tail, 'ok'];
        yield 'space before a comma' => [self::KEY . ' ' . $tail, 'ok'];
        yield 'space after a comma' => [self::KEY . ', signature="AAEC"', 'ok'];
        yield 'a name that is not read' => [self::KEY . ',a1="x"' . $tail, 'ok'];
        yield 'a name with a dash' => [self::KEY . ',a-b="x"' . $tail, 'malformed'];
        yield 'a name and a line break' => [self::KEY . ",a\n=\"x\"" . $tail, 'malformed'];
        yield 'a name and no equals sign at the end' => [self::KEY . $tail . ',a', 'malformed'];
        yield 'a name twice' => [self::KEY . ',keyId="k"' . $tail, 'malformed'];
        yield 'an empty bare value of a name not read' => [self::KEY . ',a=' . $tail, 'malformed'];
        yield 'a quote left open at the end' => [self::KEY . $tail . ',a="', 'malformed'];
        yield 'a created of 12 digits' => [self::KEY . ',created=100000000000.5' . $tail, 'ok'];
        yield 'a created of zeros before 12 digits' => [self::KEY . ',created=0000100000000000' . $tail, 'ok'];
        yield 'a created of 13 digits' => [self::KEY . ',created=1000000000000' . $tail, 'malformed'];
        yield 'the latest created' => [self::KEY . ',created=253402207200' . $tail, 'ok'];
        yield 'a created past the latest' => [self::KEY . ',created=253402207201' . $tail, 'malformed'];
        yield 'a created after a letter' => [self::KEY . ',created=a1' . $tail, 'malformed'];
        yield 'a created before a letter' => [self::KEY . ',created=1a' . $tail, 'malformed'];
        yield 'a created and a line break' => [self::KEY . ",created=\"1\n\"" . $tail, 'malformed'];
        yield 'a name covered and a line break' => [self::KEY . ",headers=\"host\n\"" . $tail, 'malformed'];
        yield 'as many names as are read' => [
            self::KEY . ',headers="' . implode(' ', array_fill(0, 16, 'host')) . '"' . $tail,
            'ok',
        ];
    }

    #[DataProvider('parameters')]
    public function testEachParameterIsReadInItsForm(string $signature, string $kind): void
    {
        self::assertSame($kind, self::kind(static fn() => self::found($signature)));
    }

    public function testAHeaderIsReadWithinItsBytesAndItsNamesAsTheyAreWritten(): void
    {
        $signature = self::KEY . ',headers="  Host  (Created) date",created=1,signature="AAEC"';
        self::assertSame(
            'ok',
            self::kind(static fn() => Presented::find(self::headers($signature), \strlen($signature), 16)),
        );
        self::assertSame(['host', '(created)', 'date'], self::found($signature)->covered);
        self::assertSame(['(created)'], self::found(self::KEY . ',created=1,signature="AAEC"')->covered);
        self::assertSame(['date'], self::found(self::KEY . ',signature="AAEC"')->covered);
        self::assertSame(
            "the delivery's signature is refused: the signature was made later than now",
            Presented::refusal('early')->getMessage(),
        );
    }

    public function testASignatureMadeLaterThanNowIsRefusedThoughItIsDatedByItsDate(): void
    {
        $presented = self::found(self::KEY . ',created=' . (self::NOW + 61) . ',headers="host date",signature="AAEC"');
        self::assertSame(
            'early',
            self::kind(static fn() => $presented->meets(['host'], 60_000, self::headers(), self::NOW * 1000)),
        );
        $dated = self::found(self::KEY . ',headers="host date",signature="AAEC"');
        self::assertSame(
            'missing',
            self::kind(static fn() => $dated->meets(['host'], 60_000, [['Host', 'inbox.example']], self::NOW * 1000)),
        );
        self::assertSame(
            'malformed',
            self::kind(static fn() => $dated->meets(['host'], 60_000, [['Date', 'soon']], self::NOW * 1000)),
        );
    }

    /** @return iterable<string, array{string, string}> */
    public static function targets(): iterable
    {
        yield 'a port' => ['https://a:80/', 'ok'];
        yield 'an IPv6 host' => ['https://[::1]/', 'ok'];
        yield 'an IPv6 host and a port' => ['https://[::1]:8443/', 'ok'];
        yield 'an IPv6 host and a port that is no number' => ['https://[::1]:x/', 'target'];
        yield 'a port and no host' => ['https://:80/', 'target'];
        yield 'an empty authority' => ['https:///', 'target'];
        yield 'a port and a line break' => ["https://inbox.example:80\n/", 'target'];
        yield 'no scheme' => ['//inbox.example/', 'target'];
        yield 'a scheme that starts with a digit' => ['1a://inbox.example/', 'target'];
        yield 'a scheme that ends with no letter' => ['a_://inbox.example/', 'target'];
        yield 'a scheme and a line break' => ["a\n://inbox.example/", 'target'];
    }

    #[DataProvider('targets')]
    public function testATargetIsSignedOnlyWhereItIsAnAbsoluteUriWithAHost(string $target, string $kind): void
    {
        self::assertSame(
            $kind,
            self::kind(static fn() => Presented::stringOf(['(request-target)'], null, 'POST', $target, [])),
        );
    }

    public function testAStringChecksEachNameAndTheAlgorithmItIsGiven(): void
    {
        self::assertSame(
            'component',
            self::kind(
                static fn() => Presented::stringOf(
                    ['(method)'],
                    null,
                    'POST',
                    'https://inbox.example/',
                    [['(method)', 'post']],
                ),
            ),
        );
        self::assertSame(
            '(created): 1',
            Presented::stringOf(['(created)'], 'another', 'POST', 'https://inbox.example/', [], ['1', 1000]),
        );
        self::assertSame('key_id', self::kind(static fn() => Presented::header("k\n", 'hs2019', ['host'])));
        self::assertSame(
            'keyId="k",algorithm="hs2019",headers="host date",signature="AAEC"',
            Presented::signed(Presented::header('k', 'hs2019', ['host', 'date']), "\0\1\2"),
        );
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
        self::assertNull(Digest::check($right, $body, \strlen($right)));
        self::assertSame(
            'digest_mismatch',
            Digest::check("{$right}, SHA-256=" . base64_encode(hash('sha256', 'another', true)), $body, 1024),
        );
        $content = 'sha-256=:' . base64_encode(hash('sha256', $body, true)) . ':';
        self::assertNull(Digest::checkContent($content, $body, \strlen($content)));
        self::assertSame('digest_too_long', Digest::checkContent($content, $body, \strlen($content) - 1));
        self::assertSame('digest_malformed', Digest::checkContent('sha-256=abc', $body, 1024));
    }

    public function testAKeyOfAnActorReadsItsPemAndAClaimedKeyAsksForItsOwner(): void
    {
        $key = new ActorKey('https://a.example/ana#main-key', 'https://a.example/ana', self::PEM);
        self::assertSame('ed25519', $key->publicKey()->kind());
        $claimed = new Claimed('https://a.example/keys/1', 'https://a.example/ana', $key->publicKey());
        self::assertSame(
            Ids::documentOf('https://a.example/ana'),
            $claimed->fetch(new Rules(), 'tester/1.0')->url->expose(),
        );
    }
}
