<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use DateTimeImmutable;
use Exception;
use Lunarlight\OpenId\Reason;
use Lunarlight\OpenId\Refused;
use Lunarlight\OpenId\Rules;
use Lunarlight\OpenId\Timing;
use Lunarlight\Tests\Support\Files;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\Stopped;
use Lunarlight\Tests\Support\Tables;
use Lunarlight\Tests\Support\Vector;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use ReflectionEnum;
use RuntimeException;
use stdClass;
use TypeError;
use ValueError;

/**
 * The extension's openid classes as an application holds them, beyond what the vectors ask: what a
 * checked token says and what it is remembered by, rules that are new rules, what each shows, and
 * the enums held to the crate's `tables.json`.
 */
final class OpenIdClassesTest extends TestCase
{
    public function testAnIdTokenSaysWhoIssuedItWhoItIsAboutItsClaimsWhichItIsAndUntilWhen(): void
    {
        $vector = Vector::read(Files::repository('vectors/openid/check/accepted.json'));
        $input = $vector->input;
        $clock = Stopped::at($input->text('now'));
        $rules = self::rules($input, ['RS256']);
        $screened = $rules->screen($input->text('token'), $clock);
        self::assertSame('https://token.actions.example', $screened->issuer);
        self::assertSame('rsa-one', $screened->keyId);
        $checked = $rules->check($input->text('token'), Vector::json($input->any('jwks')), $clock);
        self::assertSame('https://token.actions.example', $checked->issuer);
        self::assertSame('repo:org/plugin:ref:refs/heads/main', $checked->subject());
        self::assertSame('org/plugin', $checked->claim('repository'));
        self::assertSame('42', $checked->claim('repository_id'));
        self::assertSame('true', $checked->claim('ref_protected'));
        self::assertNull($checked->claim('environment'));
        self::assertSame(Vector::json($vector->expect), Vector::json(['ok' => ['id' => $checked->id]]));
        // Its expiry, and the leeway the crate takes where the rules name none.
        $leeway = Tables::of('openid')['LEEWAY'] ?? null;
        self::assertIsInt($leeway);
        self::assertEquals(new DateTimeImmutable('@' . (1_800_000_300 + $leeway)), $checked->until);
        self::assertSame(
            ['issuer' => 'https://token.actions.example', 'subject' => '[REDACTED]', 'claims' => '[REDACTED]'],
            $checked->__debugInfo(),
        );
    }

    public function testRulesThatRequireHashesAreNewRulesAndTheOldAcceptWhatTheyRefuse(): void
    {
        $input = Vector::read(Files::repository('vectors/openid/check/access-token-without-an-at-hash.json'))->input;
        $clock = Stopped::at($input->text('now'));
        $jwks = Vector::json($input->any('jwks'));
        $issued = self::rules($input, ['ES384'])->withAccessToken($input->text('access_token'));
        $required = $issued->withRequiredHashes();
        self::assertNotSame($issued, $required);
        $checked = $issued->check($input->text('token'), $jwks, $clock);
        self::assertSame('https://token.actions.example', $checked->issuer);
        try {
            $required->check($input->text('token'), $jwks, $clock);
            self::fail('a token without an at_hash was taken where the hashes are required');
        } catch (Refused $refused) {
            self::assertSame(Reason::WrongClaim, $refused->reason);
            self::assertSame('at_hash', $refused->what);
            self::assertNull($refused->timing);
            self::assertSame('openid.refused.wrong_claim', $refused->said()['id'] ?? null);
        }
    }

    public function testASetThatIsNotJsonIsRefusedAsAnUnusableKey(): void
    {
        $input = Vector::read(Files::repository('vectors/openid/check/accepted.json'))->input;
        $rules = self::rules($input, ['RS256']);
        foreach (['not JSON', '{"keys": 1}', '[]', ''] as $jwks) {
            try {
                $rules->check($input->text('token'), $jwks, Stopped::at($input->text('now')));
                self::fail("the set {$jwks} was read");
            } catch (Refused $refused) {
                self::assertSame(Reason::UnusableKey, $refused->reason, $jwks);
            }
        }
    }

    public function testRulesShowTheRedactionOfWhatTheyHold(): void
    {
        $rules = new Rules(['https://issuer.example'], ['us'], null, null, ['EdDSA'], [], []);
        self::assertSame(['rules' => '[REDACTED]'], $rules->__debugInfo());
        $nonced = new Rules(['https://issuer.example'], ['us'], null, 'n-0451', ['EdDSA'], [], []);
        self::assertSame(['rules' => '[REDACTED]', 'nonce' => '[REDACTED]'], $nonced->__debugInfo());
        $issued = $nonced->withAccessToken('at-0451')->withCode('c-0451');
        self::assertSame(
            ['rules' => '[REDACTED]', 'nonce' => '[REDACTED]', 'accessToken' => '[REDACTED]', 'code' => '[REDACTED]'],
            $issued->__debugInfo(),
        );
        self::assertSame(['rules' => '[REDACTED]'], $rules->__debugInfo(), 'the rules it was made from are kept');
    }

    public function testEveryAlgorithmOfTheCrateIsTakenAndNoOther(): void
    {
        $algorithms = Tables::of('openid')['ALGORITHMS'] ?? null;
        self::assertIsArray($algorithms);
        foreach ($algorithms as $algorithm) {
            self::assertIsString($algorithm);
            new Rules(['https://issuer.example'], ['us'], null, null, [$algorithm], [], []);
        }
        foreach (['HS256', 'none', 'rs256', 'ES512'] as $other) {
            try {
                new Rules(['https://issuer.example'], ['us'], null, null, [$other], [], []);
                self::fail("{$other} was taken");
            } catch (ValueError) {
                self::addToAssertionCount(1);
            }
        }
    }

    public function testEachTimeAndEachReasonIsTheCratesAndSaysWhatTheEngineSays(): void
    {
        $tables = Tables::of('openid');
        $timings = $tables['TIMINGS'] ?? null;
        $refusals = $tables['REFUSALS'] ?? null;
        self::assertIsArray($timings);
        self::assertIsArray($refusals);
        self::assertSame(array_column($timings, 0), array_column(Timing::cases(), 'value'));
        self::assertSame(array_column($refusals, 0), array_column(Reason::cases(), 'value'));
        $says = array_column($timings, 1, 0);
        foreach (Timing::cases() as $timing) {
            self::assertSame($says[$timing->value], $timing->says());
        }
        foreach ($refusals as $refusal) {
            self::assertIsArray($refusal);
            [$kind, $message] = $refusal;
            self::assertIsString($kind);
            self::assertIsString($message);
            $said = strtr($message, ['{what}' => 'sub', '{timing}' => $says['not_yet']]);
            self::assertSame($said, Reason::from($kind)->message('sub', Timing::NotYet));
            $refused = new Refused(Reason::from($kind), 'sub', Timing::NotYet);
            self::assertSame($said, $refused->getMessage());
            self::assertSame(
                [Reason::from($kind), 'sub', Timing::NotYet],
                [$refused->reason, $refused->what, $refused->timing],
            );
            self::assertSame($kind, $refused->kind());
        }
        // A time not named is one that expired, as every language makes it.
        $late = Reason::OutsideTolerance->message('');
        $expired = $says['expired'];
        self::assertIsString($expired);
        self::assertNotSame('', $expired);
        self::assertStringEndsWith($expired, $late);
        self::assertSame($late, new Refused(Reason::OutsideTolerance)->getMessage());
        foreach ([Timing::class, Reason::class] as $enum) {
            self::assertSame('string', (string) (new ReflectionEnum($enum))->getBackingType(), $enum);
        }
    }

    public function testARefusalIsARuntimeExceptionThatHoldsTheOneBeforeIt(): void
    {
        $before = new Exception('before');
        $refused = new Refused(Reason::WrongSignature, previous: $before);
        // @phpstan-ignore staticMethod.alreadyNarrowedType (the extension is held to what the stub declares)
        self::assertInstanceOf(RuntimeException::class, $refused);
        self::assertSame($before, $refused->getPrevious());
        self::assertSame('openid.refused.wrong_signature', $refused->said()['id'] ?? null);
        self::assertSame([null, null], [$refused->what, $refused->timing]);
        self::assertNull(new Refused(Reason::WrongSignature, null, null, null)->getPrevious());
        self::assertTrue((new ReflectionClass(Refused::class))->isFinal());
        foreach ([
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            'a reason by its name' => static fn(): Refused => new Refused('malformed'),
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            'a time by its name' => static fn(): Refused => new Refused(Reason::OutsideTolerance, timing: 'expired'),
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            'a previous not thrown' => static fn(): Refused => new Refused(Reason::Critical, previous: new stdClass()),
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            'a message about no text' => static fn(): string => Reason::Malformed->message(1),
        ] as $misused => $made) {
            try {
                $made();
                self::fail("{$misused} was taken");
            } catch (TypeError) {
                self::addToAssertionCount(1);
            }
        }
    }

    /**
     * The rules of the token `input` presents, signed with one of `algorithms`, which ask nothing
     * else.
     *
     * @param list<string> $algorithms
     */
    private static function rules(Input $input, array $algorithms): Rules
    {
        return new Rules($input->texts('issuers'), $input->texts('audiences'), null, null, $algorithms, [], []);
    }
}
