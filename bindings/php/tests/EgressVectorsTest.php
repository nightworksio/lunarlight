<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Egress\Inward;
use Lunarlight\Egress\NotAPinList;
use Lunarlight\Egress\NotAProxy;
use Lunarlight\Egress\Outward;
use Lunarlight\Egress\Policy;
use Lunarlight\Ip\Address;
use Lunarlight\Secret\Bound;
use Lunarlight\Secret\Secret;
use Lunarlight\Socket\Dial;
use Lunarlight\Socket\NotADial;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;
use RuntimeException;
use stdClass;
use Throwable;

/**
 * The vectors under `vectors/egress/` that a policy answers by itself, answered by the extension's
 * classes as the crate's own runner answers them: a dial judged before it is made (`dial/`), how a
 * proxy's URL is reached and who asks is told (`proxy/`), the pins a list writes (`pins/`), and the
 * ranges refused as internal (`ranges/`). The shapes are written at the head of
 * `crates/lunarlight-egress/tests/vectors.rs`. Whatever is answered, no dump of the policy or of
 * the answer shows the proxy's password, who asks, or a line of the list.
 */
final class EgressVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'egress';

    protected function answer(Input $input): array
    {
        $case = (string) $this->dataName();

        return match (strtok($case, '/')) {
            'dial' => self::dialed($input),
            'proxy' => self::proxied($input),
            'pins' => self::pinned($input),
            'ranges' => ['ok' => array_map(strval(...), Policy::internalRanges())],
            default => throw new RuntimeException("no kind of case {$case}"),
        };
    }

    /** @return array<string, mixed> */
    private static function dialed(Input $input): array
    {
        [$host, $port] = [$input->text('host'), $input->number('port')];
        $tls = $input->any('tls') === true;
        $held = $input->any('held') === null ? null : $input->texts('held');
        $policy = self::judging($input->object('policy'));
        $answers = self::answers($input->any('names'));
        $cleartext = $input->has('cleartext') && $input->any('cleartext') === true;
        $secret = $input->has('bound') ? self::bound($input->object('bound')) : null;
        try {
            $dial = $tls ? Dial::tls($host, $port) : Dial::plain($host, $port);
        } catch (NotADial $refused) {
            return ['error' => $refused->kind()];
        }
        $dial = $held === null ? $dial : $dial->heldTo(array_map(Address::read(...), $held));
        $dial = $cleartext ? $dial->cleartextAllowed() : $dial;
        $dial = $secret === null ? $dial : $dial->writing($secret);

        $asked = [];
        $lookup = static function (string $name) use ($answers, &$asked): array|false {
            $asked[] = $name;

            // A name carries no case.
            return $answers[strtolower($name)] ?? [];
        };
        try {
            $judged = $policy->dialing($dial, $lookup);
        } catch (Inward $refused) {
            self::unshown('tok-4f9a', $refused);
            $misdirected = $refused->misdirected();
            if ($misdirected === null) {
                return ['error' => $refused->kind()];
            }
            self::assertSame([], $asked, 'nothing is looked up for a secret that may not go there');

            return ['error' => $refused->kind(), 'reason' => $misdirected->kind()];
        }
        $addresses = $judged->addresses;

        return ['ok' => [
            'host' => $judged->host,
            'addresses' => $addresses === null ? null : array_map(strval(...), $addresses),
        ]];
    }

    /**
     * What a lookup answers for each name: its addresses, or `false` where a case gives a text, why
     * the name could not be looked up.
     *
     * @return array<string, list<string>|false>
     */
    private static function answers(mixed $names): array
    {
        $answers = [];
        foreach ($names instanceof stdClass ? get_object_vars($names) : [] as $name => $found) {
            $answers[$name] = \is_array($found) ? array_values(array_filter($found, is_string(...))) : false;
        }

        return $answers;
    }

    /** The policy a case of a dial is judged by. */
    private static function judging(Input $judged): Policy
    {
        $policy = new Policy()->outward(Outward::from($judged->text('outward')));
        $hosts = $judged->any('hosts') === null ? null : $judged->texts('hosts');
        $policy = $hosts === null ? $policy : $policy->only($hosts);
        $policy = match ($judged->text('special_use')) {
            'refused' => $policy,
            'looked_up' => $policy->specialUseLookedUp(),
            default => throw new RuntimeException('no policy takes special-use names so'),
        };
        $policy = $judged->has('one_label') ? $policy->oneLabel($judged->texts('one_label')) : $policy;

        return $judged->has('own')
            ? $policy->own(array_map(Address::read(...), $judged->texts('own')))
            : $policy;
    }

    /** The secret a dial writes, bound as a case says. */
    private static function bound(Input $bound): Secret
    {
        $hosts = Bound::of($bound->texts('hosts'));
        $hosts = $bound->any('plain') === true ? $hosts->overPlain() : $hosts;

        return new Secret('tok-4f9a', $bound->text('name'))->boundTo($hosts);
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
