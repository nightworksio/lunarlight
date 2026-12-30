<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Psr;

use Closure;
use Lunarlight\Secret\Secret;
use Lunarlight\Webhook\Refused;
use Lunarlight\Webhook\Sent;
use Lunarlight\Webhook\Verified;
use Lunarlight\Webhook\Verifier;
use Psr\Http\Message\ResponseFactoryInterface;
use Psr\Http\Message\ResponseInterface;
use Psr\Http\Message\ServerRequestInterface;
use Psr\Http\Message\StreamFactoryInterface;
use Psr\Http\Server\MiddlewareInterface;
use Psr\Http\Server\RequestHandlerInterface;
use SensitiveParameter;
use Throwable;

/**
 * Lets a delivery through once it is verified, with its {@see Verified} as the request's attribute
 * of that name.
 *
 * Every other request gets the same empty 401, so it says nothing to whoever is guessing: one the
 * verifier refuses, and one it throws anything else for, so a request it cannot read is never let
 * through and never answered otherwise.
 */
final readonly class VerifyWebhook implements MiddlewareInterface
{
    /**
     * The address a vendor signs may carry a credential of its own, so it is held as a secret, which
     * no printer shows.
     */
    private ?Secret $url;

    /**
     * @param string|Secret|null $url the address the vendor was given, without a query, for a vendor
     *                                that signs it
     * @param ?Closure(Refused): mixed $refused told why a delivery is refused, such as to log it
     * @param ?Closure(Throwable): mixed $failed told what else the verifier threw, such as to log it
     */
    public function __construct(
        private Verifier $verifier,
        private ResponseFactoryInterface $responses,
        private StreamFactoryInterface $streams,
        #[SensitiveParameter]
        string|Secret|null $url = null,
        private ?Closure $refused = null,
        private ?Closure $failed = null,
    ) {
        $this->url = \is_string($url) ? new Secret($url) : $url;
    }

    public function process(ServerRequestInterface $request, RequestHandlerInterface $handler): ResponseInterface
    {
        $body = (string) $request->getBody();
        try {
            $verified = $this->verifier->verify($request->getHeaders(), $body, $this->sent($request));
        } catch (Refused $refused) {
            $this->refused?->__invoke($refused);

            return $this->responses->createResponse(401);
        } catch (Throwable $failed) {
            $this->failed?->__invoke($failed);

            return $this->responses->createResponse(401);
        }

        // The body may be one that can be read once, and then nothing would be left of it.
        return $handler->handle(
            $request->withBody($this->streams->createStream($body))->withAttribute(Verified::class, $verified),
        );
    }

    private function sent(ServerRequestInterface $request): ?Sent
    {
        if ($this->url === null) {
            return null;
        }
        $query = $request->getUri()->getQuery();

        return new Sent($request->getMethod(), $this->url->expose() . ($query === '' ? '' : "?{$query}"));
    }
}
