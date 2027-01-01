<?php

declare(strict_types=1);

namespace Lunarlight\Package\Tests\Webhook;

use Closure;
use DateTimeImmutable;
use Error;
use Lunarlight\Package\Tests\Support\Remembered;
use Lunarlight\Secret\Secret;
use Lunarlight\Webhook\Psr\Replays;
use Lunarlight\Webhook\Psr\VerifyWebhook;
use Lunarlight\Webhook\Reason;
use Lunarlight\Webhook\Refused;
use Lunarlight\Webhook\Scheme;
use Lunarlight\Webhook\Signer;
use Lunarlight\Webhook\Vendor;
use Lunarlight\Webhook\Verified;
use Lunarlight\Webhook\Verifier;
use Nyholm\Psr7\Factory\Psr17Factory;
use Nyholm\Psr7\Response;
use Nyholm\Psr7\ServerRequest;
use PHPUnit\Framework\TestCase;
use Psr\Http\Message\ResponseInterface;
use Psr\Http\Message\ServerRequestInterface;
use Psr\Http\Message\StreamInterface;
use Psr\Http\Server\RequestHandlerInterface;
use RuntimeException;
use stdClass;
use Throwable;
use ValueError;

/** The PSR-15 middleware of webhook, over the extension's verifier. */
final class VerifyWebhookTest extends TestCase implements RequestHandlerInterface
{
    private ?ServerRequestInterface $handled = null;

    /** How often a delivery was handed to the handler. */
    private int $times = 0;

    /** What the handler answers, or throws where it is no status. */
    private int|Throwable $outcome = 204;

    public function testAVerifiedDeliveryIsHandledWithItsBody(): void
    {
        $answer = $this->process(
            new Verifier(Scheme::token('X-Acme'), 'token'),
            new ServerRequest('POST', '/', ['X-Acme' => 'token'], 'body'),
        );

        self::assertSame(204, $answer->getStatusCode());
        self::assertSame('body', $this->handled?->getBody()->getContents());
        $verified = $this->handled->getAttribute(Verified::class);
        self::assertInstanceOf(Verified::class, $verified);
        self::assertSame('X-Acme', $verified->scheme);
    }

    public function testEveryOtherRequestIsRefusedTheSame(): void
    {
        $reasons = [];
        foreach ([['X-Acme' => 'guess'], []] as $headers) {
            $answer = $this->process(
                new Verifier(Scheme::token('X-Acme'), 'token'),
                new ServerRequest('POST', '/', $headers),
                refused: static function (Refused $refused) use (&$reasons): void {
                    $reasons[] = $refused->reason;
                },
            );
            self::assertSame(401, $answer->getStatusCode());
            self::assertSame('', (string) $answer->getBody());
        }
        self::assertNull($this->handled);
        self::assertSame([Reason::WrongSignature, Reason::Missing], $reasons);
        $stripe = $this->process(new Verifier(Vendor::Stripe), new ServerRequest('POST', '/'));
        self::assertSame(401, $stripe->getStatusCode());
    }

    /** A request the verifier throws for, as one with a header it cannot read, is refused the same. */
    public function testARequestTheVerifierThrowsForIsRefusedTheSame(): void
    {
        $request = $this->createStub(ServerRequestInterface::class);
        $request->method('getHeaders')->willReturn(['X-Acme' => [new stdClass()]]);
        $request->method('getBody')->willReturn(new Psr17Factory()->createStream('body'));
        $thrown = [];
        $refused = [];
        $answer = $this->process(
            new Verifier(Scheme::token('X-Acme'), 'token'),
            $request,
            refused: static function (Refused $refusal) use (&$refused): void {
                $refused[] = $refusal;
            },
            failed: static function (Throwable $failure) use (&$thrown): void {
                $thrown[] = $failure;
            },
        );

        self::assertSame(401, $answer->getStatusCode());
        self::assertSame('', (string) $answer->getBody());
        self::assertNull($this->handled);
        self::assertSame([], $refused);
        self::assertCount(1, $thrown);
        self::assertInstanceOf(Error::class, $thrown[0]);
        $silent = $this->process(new Verifier(Scheme::token('X-Acme'), 'token'), $request);
        self::assertSame(401, $silent->getStatusCode());
    }

    public function testAReplayIsRefusedAsEveryOtherRequestIs(): void
    {
        $replays = Replays::refused(new Remembered());
        $verifier = new Verifier(self::scheme(), 'key');
        $reasons = [];
        $refused = static function (Refused $refused) use (&$reasons): void {
            $reasons[] = $refused->reason;
        };

        $first = $this->process($verifier, self::signed(), refused: $refused, replays: $replays);
        $again = $this->process($verifier, self::signed(), refused: $refused, replays: $replays);
        $other = $this->process($verifier, self::signed('other'), refused: $refused, replays: $replays);

        self::assertSame([204, 401, 204], [
            $first->getStatusCode(),
            $again->getStatusCode(),
            $other->getStatusCode(),
        ]);
        self::assertSame('', (string) $again->getBody());
        self::assertSame(2, $this->times);
        self::assertSame([Reason::Replayed], $reasons);
    }

    public function testAReplayIsHandledAgainOnlyWhereThatIsSaid(): void
    {
        $verifier = new Verifier(self::scheme(), 'key');
        foreach ([1, 2] as $times) {
            $answer = $this->process($verifier, self::signed(), replays: Replays::accepted());
            self::assertSame(204, $answer->getStatusCode());
            self::assertSame($times, $this->times);
        }
    }

    public function testADeliveryIsRememberedForAWeekOrTheTimeGiven(): void
    {
        $verifier = new Verifier(self::scheme(), 'key');
        foreach ([[null, 604_800], [1, 1], [3600, 3600]] as [$given, $seconds]) {
            $seen = new Remembered();
            $replays = $given === null ? Replays::refused($seen) : Replays::refused($seen, $given);
            $before = new DateTimeImmutable();
            $this->process($verifier, self::signed(), replays: $replays);
            $after = new DateTimeImmutable();

            self::assertCount(1, $seen->until);
            $until = array_values($seen->until)[0];
            self::assertGreaterThanOrEqual($before->modify("+{$seconds} seconds"), $until);
            self::assertLessThanOrEqual($after->modify("+{$seconds} seconds"), $until);
        }
    }

    public function testADeliveryIsNotRememberedForNoTime(): void
    {
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage('a delivery is remembered for one second or more');
        Replays::refused(new Remembered(), 0);
    }

    /** A token that is presented names no delivery, so none of them can be told from a replay. */
    public function testADeliveryThatNamesNoIdIsRefusedWhereReplaysAre(): void
    {
        $reason = null;
        $answer = $this->process(
            new Verifier(Scheme::token('X-Acme'), 'token'),
            new ServerRequest('POST', '/', ['X-Acme' => 'token'], 'body'),
            refused: static function (Refused $refused) use (&$reason): void {
                $reason = $refused->reason;
            },
            replays: Replays::refused(new Remembered()),
        );

        self::assertSame(401, $answer->getStatusCode());
        self::assertSame(Reason::Unidentified, $reason);
        self::assertSame(0, $this->times);
    }

    public function testADeliveryWhoseStoreDoesNotAnswerIsNotHandled(): void
    {
        $reason = null;
        $answer = $this->process(
            new Verifier(self::scheme(), 'key'),
            self::signed(),
            refused: static function (Refused $refused) use (&$reason): void {
                $reason = $refused->reason;
            },
            replays: Replays::refused(new Remembered(remembers: false)),
        );

        self::assertSame(401, $answer->getStatusCode());
        self::assertSame(Reason::Unkept, $reason);
        self::assertSame(0, $this->times);
    }

    public function testADeliveryWhoseHandlerThrowsIsForgottenAndTheErrorIsThrownOn(): void
    {
        $seen = new Remembered();
        $verifier = new Verifier(self::scheme(), 'key');
        $this->outcome = new RuntimeException('the handler failed');
        $failed = static function (): void {
            self::fail('what the handler throws is not told to `failed`');
        };
        try {
            $this->process($verifier, self::signed(), failed: $failed, replays: Replays::refused($seen));
            self::fail('the error was kept');
        } catch (RuntimeException $thrown) {
            self::assertSame($this->outcome, $thrown);
        }
        self::assertSame([], $seen->until);

        $this->outcome = 204;
        $again = $this->process($verifier, self::signed(), replays: Replays::refused($seen));
        self::assertSame(204, $again->getStatusCode());
        self::assertSame(2, $this->times);
    }

    public function testADeliveryIsForgottenWhereTheServerFailedAndNoOtherAnswerForgetsIt(): void
    {
        $verifier = new Verifier(self::scheme(), 'key');
        foreach ([200 => 1, 400 => 1, 499 => 1, 500 => 0, 503 => 0] as $status => $remembered) {
            $seen = new Remembered();
            $this->outcome = $status;
            $answer = $this->process($verifier, self::signed(), replays: Replays::refused($seen));
            self::assertSame($status, $answer->getStatusCode());
            self::assertCount($remembered, $seen->until, (string) $status);
        }
    }

    /** What the handler did is answered, or thrown, whether or not the store forgets. */
    public function testAStoreThatDoesNotForgetIsToldAndHidesNothing(): void
    {
        $verifier = new Verifier(self::scheme(), 'key');
        $replays = Replays::refused(new Remembered(forgets: false));
        $told = [];
        $failed = static function (Throwable $failure) use (&$told): void {
            $told[] = $failure instanceof Refused ? $failure->reason : $failure;
        };
        $this->outcome = new RuntimeException('the handler failed');
        foreach ([$failed, null] as $at => $listener) {
            try {
                $this->process($verifier, self::signed("body {$at}"), failed: $listener, replays: $replays);
                self::fail('the error was kept');
            } catch (RuntimeException $thrown) {
                self::assertSame($this->outcome, $thrown);
            }
        }
        $this->outcome = 500;
        $answer = $this->process($verifier, self::signed('other'), failed: $failed, replays: $replays);

        self::assertSame(500, $answer->getStatusCode());
        self::assertSame([Reason::Unkept, Reason::Unkept], $told);
    }

    public function testWithReplaysAcceptedAFailureAsksNoStore(): void
    {
        $this->outcome = 500;
        $failed = static function (): void {
            self::fail('nothing was to be forgotten');
        };
        $answer = $this->process(new Verifier(self::scheme(), 'key'), self::signed(), failed: $failed);
        self::assertSame(500, $answer->getStatusCode());
    }

    public function testABodyOfTheMostBytesIsHandledAndOneMoreIsNot(): void
    {
        self::assertSame(1_048_576, VerifyWebhook::MOST_BODY_BYTES);
        $verifier = new Verifier(self::scheme(), 'key');
        $most = str_repeat('a', VerifyWebhook::MOST_BODY_BYTES);
        foreach ([[$most, 204], ["{$most}a", 413]] as [$body, $status]) {
            $request = self::signed($body);
            self::assertSame($status, $this->process($verifier, $request)->getStatusCode());
            // And where the body says nothing of its length, and is read once.
            $request = $request->withBody($this->arriving($body));
            $answer = $this->process($verifier, $request);
            self::assertSame($status, $answer->getStatusCode());
            self::assertSame('', (string) $answer->getBody());
        }
        self::assertSame(2, $this->times);
        self::assertSame($most, (string) $this->handled?->getBody());
    }

    public function testTheMostBytesOfABodyAreTheCallers(): void
    {
        $verifier = new Verifier(self::scheme(), 'key');
        foreach ([['', 0, 204], ['a', 0, 413], ['abc', 3, 204], ['abcd', 3, 413]] as [$body, $most, $status]) {
            foreach ([self::signed($body), self::signed($body)->withBody($this->arriving($body))] as $request) {
                $answer = $this->process($verifier, $request, mostBodyBytes: $most);
                self::assertSame($status, $answer->getStatusCode(), "{$body} under {$most}");
            }
        }
    }

    /** One that says it is too long is refused before a byte of it is asked for. */
    public function testABodyThatSaysItIsTooLongIsNotRead(): void
    {
        $stream = $this->createMock(StreamInterface::class);
        $stream->method('getSize')->willReturn(4);
        $stream->expects(self::never())->method('read');
        $request = self::signed()->withBody($stream);

        $answer = $this->process(new Verifier(self::scheme(), 'key'), $request, mostBodyBytes: 3);
        self::assertSame(413, $answer->getStatusCode());
    }

    public function testABodyThatWasReadBeforeIsReadFromItsStart(): void
    {
        $request = self::signed();
        self::assertSame('body', $request->getBody()->getContents());

        $answer = $this->process(new Verifier(self::scheme(), 'key'), $request);
        self::assertSame(204, $answer->getStatusCode());
        self::assertSame('body', (string) $this->handled?->getBody());
    }

    public function testABodyThatCannotBeReadIsRefusedTheSame(): void
    {
        $broken = new RuntimeException('the connection ended');
        $stream = $this->createStub(StreamInterface::class);
        $stream->method('getSize')->willReturn(null);
        $stream->method('isSeekable')->willReturn(false);
        $stream->method('read')->willThrowException($broken);
        $told = null;
        $answer = $this->process(
            new Verifier(self::scheme(), 'key'),
            self::signed()->withBody($stream),
            failed: static function (Throwable $failed) use (&$told): void {
                $told = $failed;
            },
        );

        self::assertSame(401, $answer->getStatusCode());
        self::assertSame($broken, $told);
        self::assertSame(0, $this->times);
    }

    /** The address in the request is written by whoever sends it, and behind a proxy it is another. */
    public function testTheAddressIsTheOneTheVendorWasGivenWithTheQueryOfTheRequest(): void
    {
        $url = 'https://example.com/hook';
        foreach (['' => $url, '?a=b' => "{$url}?a=b"] as $query => $signed) {
            $signature = base64_encode(hash_hmac('sha1', $signed, 'token', true));
            $request = new ServerRequest('POST', "http://inside:8080/{$query}", ['X-Twilio-Signature' => $signature]);
            $verifier = new Verifier(Vendor::Twilio, 'token');

            self::assertSame(204, $this->process($verifier, $request, $url)->getStatusCode());
            $reason = null;
            $refused = static function (Refused $refused) use (&$reason): void {
                $reason = $refused->reason;
            };
            self::assertSame(401, $this->process($verifier, $request, refused: $refused)->getStatusCode());
            self::assertSame(Reason::Unaddressed, $reason);
        }
    }

    public function testTheAddressIsShownByNoPrinter(): void
    {
        $factory = new Psr17Factory();
        $verifier = new Verifier(Vendor::Twilio, 'token');
        $signed = 'https://example.com/hook?sig=opensesame';
        foreach ([$signed, new Secret($signed)] as $url) {
            $middleware = new VerifyWebhook($verifier, $factory, $factory, Replays::accepted(), $url);
            ob_start();
            var_dump($middleware);
            $dumped = (string) ob_get_clean();
            foreach ([$dumped, print_r($middleware, true), var_export($middleware, true)] as $shown) {
                self::assertStringNotContainsString('opensesame', $shown);
            }
        }
    }

    public function handle(ServerRequestInterface $request): ResponseInterface
    {
        $this->handled = $request;
        ++$this->times;
        if ($this->outcome instanceof Throwable) {
            throw $this->outcome;
        }

        return new Response($this->outcome);
    }

    /** A delivery of `$body` as its sender signs it, which signs no time. */
    private static function signed(string|StreamInterface $body = 'body'): ServerRequest
    {
        return new ServerRequest('POST', '/', new Signer(self::scheme(), 'key')->sign((string) $body), $body);
    }

    private static function scheme(): Scheme
    {
        return Scheme::body('X-Sig');
    }

    /** A body that is read once and says nothing of its length, as one that is still arriving. */
    private function arriving(string $body): StreamInterface
    {
        $stream = $this->createStub(StreamInterface::class);
        $stream->method('getSize')->willReturn(null);
        $stream->method('isSeekable')->willReturn(false);
        $stream->method('rewind')->willThrowException(new RuntimeException('it is read once'));
        $stream->method('read')->willReturnCallback(static function (int $length) use (&$body): string {
            $read = substr($body, 0, $length);
            $body = substr($body, $length);

            return $read;
        });

        return $stream;
    }

    /**
     * @param ?Closure(Refused): void $refused
     * @param ?Closure(Throwable): void $failed
     * @param int<0, max> $mostBodyBytes
     */
    private function process(
        Verifier $verifier,
        ServerRequestInterface $request,
        ?string $url = null,
        ?Closure $refused = null,
        ?Closure $failed = null,
        ?Replays $replays = null,
        int $mostBodyBytes = VerifyWebhook::MOST_BODY_BYTES,
    ): ResponseInterface {
        $factory = new Psr17Factory();

        return new VerifyWebhook(
            $verifier,
            $factory,
            $factory,
            $replays ?? Replays::accepted(),
            $url,
            $refused,
            $failed,
            $mostBodyBytes,
        )->process($request, $this);
    }
}
