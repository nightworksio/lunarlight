<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Egress\NotAPinList;
use Lunarlight\Egress\NotAProxy;
use Lunarlight\Egress\Policy;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;
use RuntimeException;
use Throwable;

/**
 * The vectors under `vectors/egress/` that a policy answers by itself, answered by the extension's
 * classes as the crate's own runner answers them: how a proxy's URL is reached and who asks is
 * told (`proxy/`), the pins a list writes (`pins/`), and the ranges refused as internal
 * (`ranges/`). The shapes are written at the head of `crates/lunarlight-egress/tests/vectors.rs`.
 * Whatever is answered, no dump of the policy or of
 * the answer shows the proxy's password, who asks, or a line of the list.
 */
final class EgressVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'egress';

    /**
     * A dial's, a handshake's and a tunnel's judgment ask a resolver the policy calls, which a
     * socket holds inside the extension and no PHP code hands over: they are answered where a
     * socket opens, by the crate's own runner. So is a request's, whose lookup is also timed on
     * that resolver's clock, and a request's that is held to a deadline (`deadline/`), keeps cookies
     * (`cookies/`) or carries a secret bound to hosts (`bound/`), each sent through the policy to a
     * client and a resolver of the runner's own.
     */
    protected const array PASSED_OVER = [
        'dial/',
        'handshake/',
        'tunnel/',
        'request/',
        'deadline/',
        'cookies/',
        'bound/',
    ];

    protected function answer(Input $input): array
    {
        $case = (string) $this->dataName();

        return match (strtok($case, '/')) {
            'proxy' => self::proxied($input),
            'pins' => self::pinned($input),
            'ranges' => ['ok' => array_map(strval(...), Policy::internalRanges())],
            default => throw new RuntimeException("no kind of case {$case}"),
        };
    }

    /** @return array<string, mixed> */
    private static function proxied(Input $input): array
    {
        $url = $input->text('url');
        $policy = new Policy()->proxy(new Secret($url));
        $policy = match ($input->text('proxy_basic')) {
            'over_tls' => $policy,
            'in_the_clear' => $policy->proxyCredentialsInTheClear(),
            default => throw new RuntimeException('no policy sends a proxy\'s user so'),
        };
        $password = self::password($url);
        try {
            $at = $policy->proxyAt(new Secret($url));
        } catch (NotAProxy $refused) {
            self::unshown($password, $policy, $refused);

            return ['error' => $refused->reason->value];
        }
        $told = $at->authorization()?->expose();
        self::unshown($password, $policy, $at);
        if ($told !== null) {
            self::unshown(substr($told, \strlen('Basic ')), $policy, $at);
        }

        return ['ok' => ['host' => $at->host, 'port' => $at->port, 'tls' => $at->secured, 'authorization' => $told]];
    }

    /** @return array<string, mixed> */
    private static function pinned(Input $input): array
    {
        $list = $input->text('list');
        try {
            return ['ok' => new Policy()->pins($list)->pins];
        } catch (NotAPinList $refused) {
            $lines = preg_split('/\R/', $list);
            foreach ($lines === false ? [] : $lines as $line) {
                if (\strlen(trim($line)) > 1) {
                    self::unshown(trim($line), $refused);
                }
            }
            $line = $refused->listLine;

            return $line === null ? ['error' => $refused->kind()] : ['error' => $refused->kind(), 'line' => $line];
        }
    }

    /** The password in a proxy's URL, or nothing where it carries none. */
    private static function password(string $url): ?string
    {
        $login = strstr(substr((string) strstr($url, '://'), 3), '@', true);
        $colon = $login === false ? false : strpos($login, ':');

        return $login === false || $colon === false ? null : substr($login, $colon + 1);
    }

    /**
     * That no dump of `shown` holds `held`, where there is something held, nor the message of a
     * refusal: what a refusal's trace holds is the test's own, which a `NoTraceShowsTest` reads.
     */
    private static function unshown(?string $held, object ...$shown): void
    {
        if ($held === null || $held === '') {
            return;
        }
        foreach ($shown as $object) {
            $printed = $object instanceof Throwable
                ? $object->getMessage()
                : print_r($object, true) . var_export($object, true);
            if (str_contains($printed, $held)) {
                throw new RuntimeException($object::class . ' shows what it holds');
            }
        }
    }
}
