<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Error;
use Lunarlight\ActivityPub;
use Lunarlight\Crypto\PublicKey;
use Lunarlight\Http\Headers;
use Lunarlight\Http\Response;
use Lunarlight\Tests\Support\Federated;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use ReflectionMethod;

/**
 * Nothing a class of `Lunarlight\ActivityPub\` holds can be printed (AGENTS.md rule 3), as each
 * other component's test holds its own: each made, a delivery holding a signed body and headers
 * that are nobody's word yet, printed every way PHP prints an object and refused by `serialize`.
 * Documents are published, so what is read of them is shown; what no printing may show of any is
 * the private key a delivery is signed with.
 */
final class ActivityPubPrintsNothingTest extends TestCase
{
    /** What a delivery's body says, which its `Signed` holds and no printing shows. */
    private const string BODY = '"type":"Follow"';

    /** The classes only the extension makes. */
    private const array MADE_BY_IT = [
        ActivityPub\ActorKey::class, ActivityPub\Actor::class, ActivityPub\Owned::class, ActivityPub\Claimed::class,
        ActivityPub\ActivityObject::class, ActivityPub\Activity::class, ActivityPub\Signed::class,
        ActivityPub\Verified::class, ActivityPub\Outcome::class, ActivityPub\WebFinger\Account::class,
        ActivityPub\WebFinger\Resource::class, ActivityPub\WebFinger\Asked::class,
        ActivityPub\NodeInfo\Located::class,
    ];

    /**
     * Every class of activitypub the extension registers, as each other component's `made()` lists
     * its own, a class of static methods alone made by none.
     *
     * @return array<class-string, non-empty-list<(Closure(): object)|string|null>>
     */
    public static function made(): array
    {
        $actor = static fn(): ActivityPub\Actor => ActivityPub\Actor::read(Federated::actor(), Federated::ACTOR);
        $activity = static fn(): ActivityPub\Activity => ActivityPub\Activity::read(
            '{"@context":"https://www.w3.org/ns/activitystreams","type":"Undo","actor":"https://a.example/u",'
            . '"object":{"id":"https://a.example/f/1","type":"Follow"}}',
        );
        $owned = static fn(): ActivityPub\Owned => ActivityPub\Owned::kept(
            Federated::KEY_ID,
            Federated::ACTOR,
            PublicKey::fromPem(Federated::PEM),
        );
        $account = static fn(): ActivityPub\WebFinger\Account => ActivityPub\WebFinger\Account::parse(
            'ana@social.example',
        );
        $software = static fn(): ActivityPub\NodeInfo\Software => new ActivityPub\NodeInfo\Software('relay', '1.0');

        return [
            ActivityPub\ActivityPubError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => ActivityPub\Activity::read('[]')),
                Federated::PRIVATE,
            ],
            ActivityPub\Ids::class => [static fn(): object => new ActivityPub\Ids()->withHttp(), Federated::PRIVATE],
            ActivityPub\Limits::class => [static fn(): object => new ActivityPub\Limits()->bytes(10)],
            ActivityPub\Rules::class => [self::rules(...), Federated::PRIVATE],
            ActivityPub\Media::class => [null, Federated::PRIVATE],
            ActivityPub\Document::class => [null, Federated::PRIVATE],
            ActivityPub\Key::class => [null, Federated::PRIVATE],
            ActivityPub\Outbox::class => [null, Federated::PRIVATE],
            ActivityPub\ActorKey::class => [static fn(): object => $actor()->keys[0], Federated::PRIVATE],
            ActivityPub\Actor::class => [$actor, Federated::PRIVATE],
            ActivityPub\Owned::class => [$owned, Federated::PRIVATE],
            ActivityPub\Claimed::class => [
                static fn(): object => ActivityPub\Key::read(
                    '{"@context":"https://www.w3.org/ns/activitystreams","id":"https://social.example/keys/1",'
                    . '"type":"Key","owner":"https://social.example/users/ana","publicKeyPem":'
                    . json_encode(Federated::PEM, JSON_THROW_ON_ERROR) . '}',
                    'https://social.example/keys/1',
                ),
                Federated::PRIVATE,
            ],
            ActivityPub\ActivityObject::class => [
                static fn(): object => $activity()->object ?? throw new Error('the activity carries its object'),
                Federated::PRIVATE,
            ],
            ActivityPub\Activity::class => [$activity, Federated::PRIVATE],
            ActivityPub\Inbox::class => [
                static fn(): object => new ActivityPub\Inbox(Federated::HOST)->within(1000),
                Federated::PRIVATE,
            ],
            ActivityPub\Signed::class => [Federated::signed(...), self::BODY, Federated::PRIVATE],
            ActivityPub\Verified::class => [
                static fn(): object => Federated::signed()->verify($owned()),
                Federated::PRIVATE,
            ],
            ActivityPub\Outcome::class => [
                static fn(): object => ActivityPub\Outbox::outcome(
                    new Response(429, Headers::received([['Retry-After', '2']])),
                ),
                Federated::PRIVATE,
            ],
            ActivityPub\WebFinger\Account::class => [$account, Federated::PRIVATE],
            ActivityPub\WebFinger\Resource::class => [
                static fn(): object => ActivityPub\WebFinger\Resource::ofAccount($account()),
                Federated::PRIVATE,
            ],
            ActivityPub\WebFinger\Asked::class => [
                static fn(): object => ActivityPub\WebFinger\Asked::of('resource=acct%3Aana%40social.example'),
                Federated::PRIVATE,
            ],
            ActivityPub\WebFinger\Link::class => [
                static fn(): object => new ActivityPub\WebFinger\Link('self')->to(Federated::ACTOR),
                Federated::PRIVATE,
            ],
            ActivityPub\WebFinger\Jrd::class => [
                static fn(): object => ActivityPub\WebFinger\Jrd::ofActor($account(), Federated::ACTOR),
                Federated::PRIVATE,
            ],
            ActivityPub\NodeInfo\Located::class => [
                static fn(): object => ActivityPub\NodeInfo\Located::read(
                    ActivityPub\NodeInfo\Located::links('https://social.example/nodeinfo/2.1'),
                ),
                Federated::PRIVATE,
            ],
            ActivityPub\NodeInfo\Software::class => [$software, Federated::PRIVATE],
            ActivityPub\NodeInfo\Usage::class => [static fn(): object => new ActivityPub\NodeInfo\Usage(10)],
            ActivityPub\NodeInfo\NodeInfo::class => [
                static fn(): object => new ActivityPub\NodeInfo\NodeInfo('2.1', $software(), ['activitypub']),
                Federated::PRIVATE,
            ],
        ];
    }

    /** Rules made of ids that were asked of a credential, which they keep nothing of. */
    private static function rules(): ActivityPub\Rules
    {
        $ids = new ActivityPub\Ids();
        self::assertNull($ids->origin(Federated::PRIVATE));

        return new ActivityPub\Rules($ids);
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string ...$held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, ...$held);
    }

    /** A delivery written into a text by mistake fails there. */
    public function testWhatIsHeldHasNoString(): void
    {
        self::assertFalse(new ReflectionClass(ActivityPub\Signed::class)->hasMethod('__toString'));
    }

    public function testOnlyTheExtensionMakesWhatItHandsOut(): void
    {
        foreach (self::MADE_BY_IT as $class) {
            $made = self::made()[$class][0];
            self::assertInstanceOf(Closure::class, $made);
            $constructor = new ReflectionMethod($class, '__construct');
            self::assertTrue($constructor->isPrivate(), $class);
            $refused = Printing::thrown(static fn(): mixed => $constructor->invoke($made()));
            self::assertSame(
                [Error::class, 'the object is not made: only the extension makes one'],
                [$refused::class, $refused->getMessage()],
                $class,
            );
        }
    }
}
