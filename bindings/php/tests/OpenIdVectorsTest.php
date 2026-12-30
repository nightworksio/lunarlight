<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\OpenId\Refused;
use Lunarlight\OpenId\Rules;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\Stopped;
use Lunarlight\Tests\Support\Tables;
use Lunarlight\Tests\Support\Vector;
use Lunarlight\Tests\Support\VectorsTestCase;

/**
 * Every vector under `vectors/openid/`, answered by the extension's `Rules` as the crate's own
 * runner answers it: a token held to the rules its input states, screened first with no key where
 * the input says `screen`, and checked with the issuer's set as it publishes it. What an input
 * holds is in `vectors/openid/README.md`.
 */
final class OpenIdVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'openid';

    protected function answer(Input $input): array
    {
        $clock = Stopped::at($input->text('now'));
        $rules = self::rules($input);
        $token = $input->text('token');
        // The set as its issuer publishes it, read before the screen, which may refuse the token
        // before any key is asked for.
        $jwks = Vector::json($input->any('jwks'));
        try {
            if ($input->any('screen') === true) {
                $rules->screen($token, $clock);
            }
            $checked = $rules->check($token, $jwks, $clock);
        } catch (Refused $refused) {
            $timing = $refused->timing === null ? [] : ['timing' => $refused->timing->value];

            return ['error' => $refused->reason->value, ...$timing];
        }

        return ['ok' => ['id' => $checked->id]];
    }

    /**
     * The rules an input states, each algorithm the crate's tables name where it names none.
     */
    public static function rules(Input $given): Rules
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
        $algorithms = [];
        foreach ((array) (Tables::of('openid')['ALGORITHMS'] ?? []) as $name) {
            self::assertIsString($name);
            $algorithms[] = $name;
        }
        $rules = new Rules(
            $given->texts('issuers'),
            $given->texts('audiences'),
            $given->maybe('party'),
            $given->maybe('nonce'),
            $given->has('algorithms') ? $given->texts('algorithms') : $algorithms,
            $within,
            $claims,
        );
        $accessToken = $given->maybe('access_token');
        if ($accessToken !== null) {
            $rules = $rules->withAccessToken($accessToken);
        }
        $code = $given->maybe('code');
        if ($code !== null) {
            $rules = $rules->withCode($code);
        }
        if ($given->any('require_hashes') === true) {
            $rules = $rules->withRequiredHashes();
        }

        return $rules;
    }
}
