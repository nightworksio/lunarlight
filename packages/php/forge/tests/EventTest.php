<?php

declare(strict_types=1);

namespace Lunarlight\Forge\Tests;

use Lunarlight\Forge\Delivery;
use Lunarlight\Forge\EventKind;
use Lunarlight\Forge\EventLimits;
use Lunarlight\Forge\Forge;
use Lunarlight\Forge\ForgeError;
use Lunarlight\Forge\Kind;
use Lunarlight\Forge\Push;
use PHPUnit\Framework\TestCase;

final class EventTest extends TestCase
{
    private const string SHA = '0123456789abcdef0123456789abcdef01234567';

    public function testADeliveryIsNamedByTheHeaderOnlyItsForgeSendsWhateverShapeItsHeadersHave(): void
    {
        $headers = ['X-GitHub-Event' => 'push', 'x-gitea-event' => ['release', 'push']];
        $gitea = Delivery::fromHeaders($headers);
        self::assertSame([Forge::Forgejo, 'release', EventKind::Release], [
            $gitea->forge(), $gitea->name(), $gitea->kind(),
        ]);
        $github = Delivery::fromForge(Forge::GitHub, $headers);
        self::assertSame([Forge::GitHub, EventKind::Push], [$github->forge(), $github->kind()]);
        // A header with no value names nothing, and the next is read.
        $passed = Delivery::fromHeaders(['X-Forgejo-Event' => [], 'X-Gitea-Event' => [null], 'X-Gitlab-Event' => 'x']);
        self::assertSame([Forge::GitLab, EventKind::Other], [$passed->forge(), $passed->kind()]);
        foreach ([[], ['X-GitHub-Event' => ''], ['X-Gogs-Event' => 'push'], [7 => 'push']] as $none) {
            try {
                Delivery::fromHeaders($none);
                self::fail('a delivery was named');
            } catch (ForgeError $error) {
                self::assertSame(Kind::NotAnEvent, $error->reason());
            }
        }
        try {
            Delivery::fromForge(Forge::GitLab, $headers);
            self::fail('a delivery was named');
        } catch (ForgeError $error) {
            self::assertSame("the delivery's headers name no forge's event", $error->getMessage());
        }
    }

    public function testEachForgeSEventsAreNamedAsTheRustCrateNamesThem(): void
    {
        foreach ([
            [Forge::GitHub, 'workflow_run_success', EventKind::Other],
            [Forge::Forgejo, 'workflow_run_success', EventKind::WorkflowRun],
            [Forge::Forgejo, 'action_run_', EventKind::Other],
            [Forge::Forgejo, 'workflow_run', EventKind::WorkflowRun],
            [Forge::GitLab, 'push', EventKind::Other],
            [Forge::GitLab, 'Tag Push Hook', EventKind::Push],
        ] as [$forge, $name, $kind]) {
            self::assertSame($kind, EventKind::named($forge, $name), "{$forge->value} {$name}");
        }
    }

    public function testABodyIsReadWithinTheBytesItIsLetRead(): void
    {
        $push = Delivery::fromHeaders(['X-GitHub-Event' => 'push']);
        $body = self::pushed(1);
        self::assertInstanceOf(Push::class, $push->read($body));
        self::assertInstanceOf(Push::class, $push->read($body, new EventLimits()->bytes(\strlen($body))));
        try {
            $push->read($body, new EventLimits()->bytes(\strlen($body) - 1));
            self::fail('a body longer than is read was read');
        } catch (ForgeError $error) {
            self::assertSame(Kind::TooLong, $error->reason());
        }
        $ping = Delivery::fromHeaders(['X-GitHub-Event' => 'ping']);
        self::assertNull($ping->read('not json', new EventLimits()->bytes(0)));
    }

    public function testAGitHubPushOfAsManyCommitsAsGitHubListsIsCutShort(): void
    {
        $push = Delivery::fromHeaders(['X-GitHub-Event' => 'push']);
        $read = static function (int $count, ?EventLimits $limits = null) use ($push): Push {
            $found = $push->read(self::pushed($count), $limits);
            self::assertInstanceOf(Push::class, $found);

            return $found;
        };
        self::assertTrue($read(EventLimits::GITHUB_PUSHED)->cutShort());
        self::assertFalse($read(EventLimits::GITHUB_PUSHED - 1)->cutShort());
        self::assertFalse($read(25)->cutShort());
        $cut = $read(3, new EventLimits()->commits(2));
        self::assertSame([2, ['f0', 'f1'], true], [\count($cut->commits()), $cut->paths(), $cut->cutShort()]);
        self::assertFalse($read(3, new EventLimits()->githubPushed(4))->cutShort());
        // A path of digits is a path, and not a key PHP makes a number of.
        $digits = $push->read((string) json_encode([
            'ref' => 'refs/heads/main', 'before' => self::SHA, 'after' => self::SHA,
            'commits' => [['id' => 'a', 'message' => 'm', 'added' => ['10', '10'], 'modified' => ['9']]],
            'repository' => ['full_name' => 'acme/app'],
        ]));
        self::assertInstanceOf(Push::class, $digits);
        self::assertSame(['10', '9'], $digits->paths());
    }

    public function testTheLimitsHoldWhatTheyAreSetToAndNoLessThanTheyMay(): void
    {
        $limits = new EventLimits();
        self::assertSame(
            [EventLimits::MOST_EVENT_BYTES, EventLimits::MOST_PUSHED, EventLimits::GITHUB_PUSHED],
            [$limits->mostBytes(), $limits->mostCommits(), $limits->mostGithubPushed()],
        );
        $least = $limits->bytes(-1)->commits(0)->githubPushed(0);
        self::assertSame([0, 1, 1], [$least->mostBytes(), $least->mostCommits(), $least->mostGithubPushed()]);
        $set = $limits->bytes(9)->commits(7)->githubPushed(5);
        self::assertSame([9, 7, 5], [$set->mostBytes(), $set->mostCommits(), $set->mostGithubPushed()]);
    }

    /** A GitHub push of `count` commits, each adding a file of its own, as its body's text. */
    private static function pushed(int $count): string
    {
        $commits = [];
        for ($at = 0; $at < $count; $at++) {
            $commits[] = ['id' => "c{$at}", 'message' => 'm', 'added' => ["f{$at}"]];
        }

        return (string) json_encode([
            'ref' => 'refs/heads/main', 'before' => self::SHA, 'after' => self::SHA, 'commits' => $commits,
            'repository' => ['full_name' => 'acme/app'],
        ]);
    }
}
