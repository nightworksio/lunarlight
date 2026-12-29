<?php

declare(strict_types=1);

namespace Lunarlight\Package\Tests\Webhook;

use Closure;
use Lunarlight\Secret\Secret;
use Lunarlight\Webhook\Psr\VerifyWebhook;
use Lunarlight\Webhook\Reason;
use Lunarlight\Webhook\Refused;
use Lunarlight\Webhook\Scheme;
use Lunarlight\Webhook\Vendor;
use Lunarlight\Webhook\Verified;
use Lunarlight\Webhook\Verifier;
use Nyholm\Psr7\Factory\Psr17Factory;
use Nyholm\Psr7\Response;
use Nyholm\Psr7\ServerRequest;
use PHPUnit\Framework\TestCase;
use Psr\Http\Message\ResponseInterface;
use Psr\Http\Message\ServerRequestInterface;
use Psr\Http\Server\RequestHandlerInterface;

/** The PSR-15 middleware of webhook, over the extension's verifier. */
final class VerifyWebhookTest extends TestCase implements RequestHandlerInterface
{
    private ?ServerRequestInterface $handled = null;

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
            $middleware = new VerifyWebhook($verifier, $factory, $factory, $url);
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

        return new Response(204);
    }

    /** @param ?Closure(Refused): void $refused */
    private function process(
        Verifier $verifier,
        ServerRequestInterface $request,
        ?string $url = null,
        ?Closure $refused = null,
    ): ResponseInterface {
        $factory = new Psr17Factory();

        return new VerifyWebhook($verifier, $factory, $factory, $url, $refused)->process($request, $this);
    }
}
