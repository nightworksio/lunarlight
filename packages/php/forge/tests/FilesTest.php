<?php

declare(strict_types=1);

namespace Lunarlight\Forge\Tests;

use Lunarlight\Forge\Api;
use Lunarlight\Forge\Change;
use Lunarlight\Forge\Committed;
use Lunarlight\Forge\EntryKind;
use Lunarlight\Forge\File;
use Lunarlight\Forge\ForgeError;
use Lunarlight\Forge\Kind;
use Lunarlight\Forge\Revision;
use Lunarlight\Http\Response;
use Lunarlight\Http\Send;
use Lunarlight\Secret\Secret;
use Lunarlight\Tools\Dumps;
use PHPUnit\Framework\TestCase;

final class FilesTest extends TestCase
{
    private const string SHA = '0123456789abcdef0123456789abcdef01234567';

    public function testAChangeShowsNoFileSContent(): void
    {
        $change = Change::new('m')->create('a', 'hunter2')->update('b', 'xy', new Revision('r1'))->delete(
            'c',
            new Revision('r2'),
        );
        self::assertSame(['m', 3, false], [$change->message(), $change->len(), $change->isEmpty()]);
        self::assertTrue(Change::new('m')->isEmpty());
        self::assertSame(
            ['message' => 'm', 'files' => ['create a, 7 bytes', 'update b, 2 bytes, at r1', 'delete c, at r2']],
            $change->__debugInfo(),
        );
        self::assertStringNotContainsString('hunter2', print_r($change, true) . Dumps::of($change));
        self::assertSame(['create', 'a', 'hunter2', null], $change->files()[0]);
        $file = new File('a/b', 's', new Revision('r'), 'hunter2');
        self::assertSame(
            ['path' => 'a/b', 'sha' => 's', 'revision' => 'r', 'content' => '7 bytes'],
            $file->__debugInfo(),
        );
        self::assertStringNotContainsString('hunter2', print_r($file, true) . Dumps::of($file));
        self::assertSame('hunter2', $file->content());
        $sent = Api::github()->repository('a/b')->commitFiles('main', Change::new('m')->create('a', 'hunter2'));
        $sent = $sent->start();
        self::assertStringNotContainsString('aHVudGVyMg', print_r($sent, true));
        self::assertStringContainsString('aHVudGVyMg', $sent->exposedBody() ?? '');
    }

    public function testAFileIsReadAndAChangeCommittedWithAnyClient(): void
    {
        $read = Api::gitlab()->repository('a/b')->file('main', 'a/b')->run(
            static fn(): Response => new Response(
                200,
                [],
                '{"blob_id":"b","last_commit_id":"c","size":1,"encoding":"base64","content":"eA=="}',
            ),
        );
        self::assertInstanceOf(File::class, $read);
        self::assertSame(['b', 'c', 'x'], [$read->sha(), $read->revision()->asStr(), $read->content()]);
        $made = Api::codeberg()->repository('a/b')->commitFiles('main', Change::new('m')->create('a', 'x'))->run(
            static fn(): Response => new Response(201, [], '{"commit":{"sha":"c1"}}'),
        );
        self::assertInstanceOf(Committed::class, $made);
        self::assertSame('c1', $made->commit());
    }

    public function testOnlyTheRequestOfABlobIsSealed(): void
    {
        $flow = Api::github()->repository('a/b')->commitFiles('main', Change::new('m')->create('a', 'x')->create(
            'b',
            'y',
        ));
        $flow->start();
        $flow->answer(new Response(200, [], '{"commit":{"sha":"h","commit":{"tree":{"sha":"t"}}}}'));
        $flow->answer(new Response(404, [], '{}'));
        $sealed = [];
        $answers = [[404, '{}'], [201, '{"sha":"b1"}'], [201, '{"sha":"b2"}']];
        $answers = [...$answers, [201, '{"sha":"t2"}'], [201, '{"sha":"c2"}']];
        foreach ($answers as [$status, $body]) {
            $next = $flow->answer(new Response($status, [], $body));
            self::assertInstanceOf(Send::class, $next);
            $sealed[] = [basename($next->request->url->expose()), $next->request->body() instanceof Secret];
        }
        self::assertSame(
            [['blobs', true], ['blobs', true], ['trees', false], ['commits', false], ['main', false]],
            $sealed,
        );
    }

    public function testGitHubComparesEachFileAtTheHeadByItsTypeAndSha(): void
    {
        $change = Change::new('m')->update('a', 'x', new Revision('s1'))->update('b', 'y', new Revision('s2'));
        $branch = '{"commit":{"sha":"h","commit":{"tree":{"sha":"t"}}}}';
        foreach ([
            '{"type":"file","sha":"s2"}' => null,
            '{"type":"file","sha":"other"}' => Kind::Conflict,
            '{"type":"dir","sha":"s2"}' => Kind::Conflict,
            '{"type":1,"sha":"s2"}' => Kind::Conflict,
            '{"type":"file"}' => Kind::Conflict,
            '"file"' => Kind::Conflict,
            'not json' => Kind::Malformed,
        ] as $second => $kind) {
            $flow = Api::github()->repository('a/b')->commitFiles('main', $change);
            $flow->start();
            $flow->answer(new Response(200, [], $branch));
            $flow->answer(new Response(200, [], '{"type":"file","sha":"s1"}'));
            try {
                $next = $flow->answer(new Response(200, [], $second));
                self::assertNull($kind, $second);
                self::assertInstanceOf(Send::class, $next);
                self::assertStringEndsWith('/git/blobs', $next->request->url->expose());
            } catch (ForgeError $error) {
                self::assertSame($kind, $error->reason(), $second);
            }
        }
    }

    public function testEachKindOfEntryIsToldByItsTypeAndMode(): void
    {
        self::assertSame(EntryKind::File, EntryKind::of('blob', '100644'));
        self::assertSame(EntryKind::Executable, EntryKind::of('blob', '100755'));
        self::assertSame(EntryKind::Link, EntryKind::of('blob', '120000'));
        self::assertSame(EntryKind::Directory, EntryKind::of('tree', '040000'));
        self::assertSame(EntryKind::Submodule, EntryKind::of('commit', '160000'));
        self::assertNull(EntryKind::of('tag', '100644'));
        self::assertSame(
            ['file', 'executable', 'link', 'directory', 'submodule'],
            array_map(static fn(EntryKind $kind): string => $kind->value, EntryKind::cases()),
        );
    }

    public function testABranchIsMadeFromAFullShaAlone(): void
    {
        $github = Api::github()->repository('a/b');
        $refused = ['', 'abc', strtoupper(self::SHA), self::SHA . 'a', 'g' . substr(self::SHA, 1), self::SHA . "\n"];
        foreach ($refused as $from) {
            try {
                $github->createBranch('b', $from);
                self::fail("made from {$from}");
            } catch (ForgeError $error) {
                self::assertSame(Kind::BadName, $error->reason());
            }
        }
        self::assertSame(
            '{"ref":"refs/heads/b","sha":"' . str_repeat('a', 64) . '"}',
            $github->createBranch('b', str_repeat('a', 64))->start()->body(),
        );
        self::assertSame('{}', Api::gitlab()->repository('a/b')->createBranch('b', self::SHA)->start()->body());
    }
}
