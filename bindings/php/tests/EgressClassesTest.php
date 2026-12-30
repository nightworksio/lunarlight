<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Error;
use Lunarlight\Egress\NotAHost;
use Lunarlight\Egress\NotAPinList;
use Lunarlight\Egress\NotAProxy;
use Lunarlight\Egress\Outward;
use Lunarlight\Egress\Policy;
use Lunarlight\Egress\ProxyAt;
use Lunarlight\Egress\ProxyFault;
use Lunarlight\Ip\Address;
use Lunarlight\Problem\Code;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Throwable;
use TypeError;
use ValueError;

/**
 * The classes of `Lunarlight\Egress\` past what the vectors ask: each setting of a policy, read back
 * by its properties and its dump, the refusals of its lists and of a proxy, what the crate cannot be
 * asked and is refused first, and what only the extension makes.
 */
final class EgressClassesTest extends TestCase
{
    /** A pin, 64 lower-case hexadecimal digits. */
    private const string PIN = 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad';

    public function testTheStandardPolicyIsTheInternetAloneDirectly(): void
    {
        $policy = new Policy();

        self::assertSame([Outward::Only, 10_000, 30_000, null], [
            $policy->outward,
            $policy->connect,
            $policy->idle,
            $policy->pins,
        ]);
        self::assertSame([
            'outward' => 'only',
            'connect' => 10_000,
            'idle' => 30_000,
            'proxy' => 'direct',
            'only' => null,
            'oneLabel' => [],
            'own' => [],
            'roots' => null,
            'pins' => null,
            'identity' => false,
        ], $policy->__debugInfo());
    }

    public function testEachSettingAnswersANewPolicyAndLeavesThisOne(): void
    {
        $standard = new Policy();
        $policy = $standard
            ->outward(Outward::InternalAllowed)
            ->only(['example.com', '192.0.2.1'])
            ->oneLabel(['DB', 'cache'])
            ->own([Address::read('203.0.113.7')])
            ->specialUseLookedUp()
            ->connect(1_500)
            ->idle(2_500)
            ->proxy('https://proxy.example:8443/')
            ->roots('the company', "-----BEGIN CERTIFICATE-----\n")
            ->pins(self::PIN . "\n# a comment\n")
            ->identity("-----BEGIN CERTIFICATE-----\n", new Secret('a key'));

        self::assertSame([
            'outward' => 'internal_allowed',
            'connect' => 1_500,
            'idle' => 2_500,
            'proxy' => 'https://proxy.example:8443/',
            'only' => ['192.0.2.1', 'example.com'],
            'oneLabel' => ['cache', 'db'],
            'own' => ['203.0.113.7'],
            'roots' => 'the company',
            'pins' => [self::PIN],
            'identity' => true,
        ], $policy->__debugInfo());
        self::assertSame([Outward::InternalAllowed, 1_500, 2_500, [self::PIN]], [
            $policy->outward,
            $policy->connect,
            $policy->idle,
            $policy->pins,
        ]);
        self::assertSame(new Policy()->__debugInfo(), $standard->__debugInfo());
        self::assertSame('environment', new Policy()->proxyFromEnvironment()->__debugInfo()['proxy']);
        self::assertSame('names_unchecked', new Policy()->outward(Outward::NamesUnchecked)->__debugInfo()['outward']);
    }

    public function testTheUrlOfAProxyIsShownWithheld(): void
    {
        $shown = new Policy()->proxy(new Secret('https://user:hunter2@proxy.example/'))->__debugInfo()['proxy'];

        self::assertSame('[REDACTED]', $shown);
        self::assertSame('http://proxy.example/', new Policy()->proxy('http://proxy.example/')->__debugInfo()['proxy']);
    }

    public function testAProxyIsReachedAsThePolicySays(): void
    {
        $at = new Policy()->proxyAt('http://proxy.example');

        self::assertSame(
            ['proxy.example', 80, false, null],
            [$at->host, $at->port, $at->secured, $at->authorization()],
        );
        self::assertSame(
            ['host' => 'proxy.example', 'port' => 80, 'secured' => false, 'authorization' => false],
            $at->__debugInfo(),
        );

        $told = new Policy()->proxyAt(new Secret('https://user:pw@proxy.example'));
        self::assertSame('Basic ' . base64_encode('user:pw'), $told->authorization()?->expose());
        self::assertTrue($told->__debugInfo()['authorization']);

        $clear = new Policy()->proxyCredentialsInTheClear()->proxyAt('http://user:pw@proxy.example');
        self::assertSame([80, false], [$clear->port, $clear->secured]);
    }

    /** @return iterable<string, array{string, ProxyFault}> */
    public static function unreachedProxies(): iterable
    {
        yield 'no URL' => ['not a url', ProxyFault::Unreadable];
        yield 'a scheme of no proxy' => ['socks5://proxy.example', ProxyFault::Scheme];
        yield 'a user in the clear' => ['http://user:pw@proxy.example', ProxyFault::InTheClear];
    }

    #[DataProvider('unreachedProxies')]
    public function testAProxyNoConnectionGoesThroughIsRefused(string $url, ProxyFault $fault): void
    {
        $refused = Printing::thrown(static fn(): mixed => new Policy()->proxyAt($url));

        self::assertInstanceOf(NotAProxy::class, $refused);
        self::assertSame([$fault, $fault, 'not_a_proxy'], [$refused->reason, $refused->reason(), $refused->kind()]);
        self::assertExplained($refused, "The proxy is not reached: {$refused->getMessage()}.");
    }

    public function testAnEntryNoHostIsRefusedWhereItStands(): void
    {
        $refused = Printing::thrown(static fn(): mixed => new Policy()->only(['example.com', 'ab c']));

        self::assertInstanceOf(NotAHost::class, $refused);
        self::assertSame([2, 2, 'not_a_host'], [$refused->place, $refused->at, $refused->kind()]);
        self::assertIsString($refused->reason);
        self::assertStringStartsWith('host number 2 on the list', $refused->getMessage());
        $said = $refused->said();
        self::assertSame(['egress.listed.host', 2], [$said['id'] ?? null, $said['arguments']['place'] ?? null]);
        $address = Printing::thrown(static fn(): mixed => new Policy()->only(['1.2.3.04']));
        self::assertInstanceOf(NotAHost::class, $address);
        self::assertSame('address', $address->reason);
        self::assertExplained($refused, 'Host number 2 on the list is not a name or an address on its own.');
    }

    public function testAHostWithMoreThanOneLabelIsNotNamedAsOneOfThem(): void
    {
        $refused = Printing::thrown(static fn(): mixed => new Policy()->oneLabel(['db', 'api.example']));

        self::assertInstanceOf(NotAHost::class, $refused);
        self::assertSame([2, 3, 'labels'], [$refused->place, $refused->at, $refused->reason]);
        self::assertExplained($refused, 'Host number 2 on the list is not a name of one label.');
    }

    public function testAListOfPinsIsRefusedByItsLine(): void
    {
        $refused = Printing::thrown(static fn(): mixed => new Policy()->pins(self::PIN . "\n" . self::PIN . "\n"));

        self::assertInstanceOf(NotAPinList::class, $refused);
        self::assertSame(['duplicate', 'duplicate', 2], [$refused->reason, $refused->kind(), $refused->listLine]);
        self::assertSame('line 2: the pin is listed on an earlier line already', $refused->getMessage());
        self::assertExplained($refused, 'The pins are not read: the pin is listed on an earlier line already.');

        $long = Printing::thrown(static fn(): mixed => new Policy()->pins(str_repeat('#', 1 << 20)));
        self::assertInstanceOf(NotAPinList::class, $long);
        self::assertSame(['too_large', null], [$long->reason, $long->listLine]);
    }

    /** @return iterable<string, array{Closure(): mixed, class-string<Throwable>, string}> */
    public static function refusedFirst(): iterable
    {
        yield 'a host of no type' => [
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): mixed => new Policy()->only([7]),
            TypeError::class,
            'a text of UTF-8 was expected',
        ];
        yield 'a host of one label of no type' => [
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): mixed => new Policy()->oneLabel([7]),
            TypeError::class,
            'a text of UTF-8 was expected',
        ];
        yield 'an address of no type' => [
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): mixed => new Policy()->own(['203.0.113.7']),
            TypeError::class,
            'each is a Lunarlight\Ip\Address',
        ];
        yield 'a connect of no time' => [
            static fn(): mixed => new Policy()->connect(0),
            ValueError::class,
            'a timeout is a count of milliseconds from 1',
        ];
        yield 'an idle below zero' => [
            static fn(): mixed => new Policy()->idle(-1),
            ValueError::class,
            'a timeout is a count of milliseconds from 1',
        ];
        yield 'a proxy of no type' => [
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): mixed => new Policy()->proxy(...[7]),
            TypeError::class,
            'a piece of a text is a string or a Secret',
        ];
        yield 'a proxy asked of no type' => [
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): mixed => new Policy()->proxyAt(...[7]),
            TypeError::class,
            'a piece of a text is a string or a Secret',
        ];
    }

    /** @param class-string<Throwable> $class */
    #[DataProvider('refusedFirst')]
    public function testWhatTheCrateCannotBeAskedIsRefusedFirst(Closure $call, string $class, string $message): void
    {
        $this->expectException($class);
        $this->expectExceptionMessage($message);
        $call();
    }

    public function testOnlyTheExtensionMakesAProxyOrARefusal(): void
    {
        foreach ([ProxyAt::class, NotAHost::class, NotAPinList::class, NotAProxy::class] as $class) {
            $scope = self::class;
            $made = Printing::thrown(static fn(string $class): object => new $class(), $class);
            self::assertInstanceOf(Error::class, $made);
            self::assertSame("Call to private {$class}::__construct() from scope {$scope}", $made->getMessage());
        }
    }

    /** That `refused` explains itself under a code as the crate does, saying `what`. */
    private static function assertExplained(NotAHost|NotAPinList|NotAProxy $refused, string $what): void
    {
        $code = Code::declare('ACME_E0002', 400, 'Refused', 'Check.', 'https://acme.example/errors');

        self::assertSame(['ACME_E0002', $what], [$refused->explain($code)->code->code, $refused->explain($code)->what]);
    }

}
