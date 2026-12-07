<?php

declare(strict_types=1);

namespace Lunarlight\Tools\Tests;

use Lunarlight\Tools\Reached;
use PHPUnit\Framework\TestCase;
use UnexpectedValueException;

final class ReachedTest extends TestCase
{
    private const array BEFORE = [
        'Lunarlight\Native\Redact\Redactor::text' => 2,
        'Lunarlight\Redact\Internal\Rules::redacted' => 1,
        'Lunarlight\Bytes\Extension::answers' => 4,
    ];

    public function testTheCallsOfOneVectorAreThoseSinceTheOneBefore(): void
    {
        self::assertSame(['native' => 0, 'own' => 0], Reached::between('Redact', self::BEFORE, self::BEFORE));
        self::assertSame(['native' => 4, 'own' => 5], Reached::between('Redact', self::BEFORE, [
            'Lunarlight\Native\Redact\Redactor::text' => 3,
            'Lunarlight\Native\Redact\Stream::push' => 3,
            'Lunarlight\Redact\Internal\Rules::redacted' => 3,
            'Lunarlight\Redact\Internal\Fields::found' => 3,
            'Lunarlight\Bytes\Extension::answers' => 9,
        ]));
    }

    public function testOnlyTheComponentsEngineAndItsClassesOfTheExtensionCount(): void
    {
        self::assertSame(['native' => 0, 'own' => 0], Reached::between('Redact', [], [
            'Lunarlight\Native\Guard::calls' => 1,
            'Lunarlight\Native\Redaction\Redactor::text' => 1,
            'Lunarlight\Native\Locale\Tag::parse' => 1,
            'Lunarlight\Other\Native\Redact\Redactor::text' => 1,
            'Lunarlight\Redact\Redactor::text' => 1,
            'Lunarlight\Bytes\Extension::answers' => 1,
            'Lunarlight\Redact\Internally\Rules::redacted' => 1,
            'Lunarlight\Locale\Internal\Reader::read' => 1,
            'Other\Lunarlight\Redact\Internal\Rules::redacted' => 1,
            'Lunarlight\Redact\Internal\Rules::__construct' => 1,
        ]));
        self::assertSame(['native' => 1, 'own' => 2], Reached::between('Redact', [], [
            'Lunarlight\Native\Redact\Keys::none' => 1,
            'Lunarlight\Redact\Internal\ExtensionOfAnother::answers' => 1,
            'Lunarlight\Redact\Internal\Deep\Extension::answers' => 1,
        ]));
        self::assertSame(['native' => 0, 'own' => 2], Reached::between('Redact', [], [
            'Lunarlight\Redact\Internal\Rules::__constructed' => 1,
            'Lunarlight\Redact\Internal\Rules::not__construct' => 1,
            'Lunarlight\Redact\Internal\Rules::__construct' => 1,
        ]));
    }

    public function testEveryVectorIsWatchedOnceInEveryRun(): void
    {
        $once = [self::watched('a', 1), self::watched('b', 1)];
        self::assertSame([], Reached::complaints('native', ['a', 'b'], $once));
        self::assertSame(['b passed 0 times, not once'], Reached::complaints('native', ['a', 'b'], [$once[0]]));
        self::assertSame(
            ['a passed 2 times, not once'],
            Reached::complaints('native', ['a', 'b'], [...$once, $once[0]]),
        );
        self::assertSame(
            ['c is no vector of the component'],
            Reached::complaints('native', ['a', 'b'], [...$once, self::watched('c', 1)]),
        );
        self::assertSame(
            ['the component has no vectors, so nothing was shown'],
            Reached::complaints('pure', [], []),
        );
    }

    public function testWithTheExtensionEveryVectorReachesItAndNoneThePackagesEngine(): void
    {
        self::assertSame([], Reached::complaints('native', ['a'], [self::watched('a', 1)]));
        self::assertSame(
            ['a never reached the extension'],
            Reached::complaints('native', ['a'], [self::watched('a', 0, 3)]),
        );
        self::assertSame(
            ["a reached the package's own engine 1 times, with the extension loaded"],
            Reached::complaints('native', ['a'], [self::watched('a', 7, 1)]),
        );
    }

    public function testAPartThePackageAnswersAloneIsHeldOnlyToNotReachingAnExtensionThatIsNotLoaded(): void
    {
        $alone = ['spelling', 'gate/'];
        foreach ([self::watched('spelling/a', 0, 3), self::watched('gate/b', 2, 1)] as $watched) {
            self::assertSame([], Reached::complaints('native', [$watched['vector']], [$watched], $alone));
        }
        self::assertSame(
            ['spellings/a never reached the extension'],
            Reached::complaints('native', ['spellings/a'], [self::watched('spellings/a', 0)], $alone),
        );
        self::assertSame(
            ['spelling/a reached the extension 1 times, in a run without it'],
            Reached::complaints('pure', ['spelling/a'], [self::watched('spelling/a', 1)], $alone),
        );
    }

    public function testWithoutItOrWithAnotherVersionNoVectorReachesIt(): void
    {
        foreach (['pure', 'mismatch'] as $mode) {
            self::assertSame([], Reached::complaints($mode, ['a'], [self::watched('a', 0, 12)]));
            self::assertSame(
                ['a reached the extension 1 times, in a run without it'],
                Reached::complaints($mode, ['a'], [self::watched('a', 1)]),
            );
        }
        self::assertSame(['there is no run fast'], Reached::complaints('fast', ['a'], [self::watched('a', 0)]));
    }

    public function testWhatWasWatchedIsReadBackAsItWasWritten(): void
    {
        $path = self::file(Reached::line('text/a "b"', 2, 0) . "\n" . Reached::line('value/c', 0, 5));
        try {
            self::assertSame([self::watched('text/a "b"', 2), self::watched('value/c', 0, 5)], Reached::read($path));
        } finally {
            unlink($path);
        }
    }

    public function testALineThatIsNoWatchedVectorIsRefused(): void
    {
        foreach ([
            '[]',
            '"a"',
            '{"vector": 1, "native": 1, "own": 1}',
            '{"vector": "a", "native": "1", "own": 1}',
            '{"vector": "a", "native": 1, "own": null}',
            '{"native": 1, "own": 1}',
        ] as $line) {
            $path = self::file($line);
            try {
                Reached::read($path);
                self::fail("{$line} was read");
            } catch (UnexpectedValueException $refused) {
                self::assertSame("{$path} holds a line that is no watched vector", $refused->getMessage());
            } finally {
                unlink($path);
            }
        }
    }

    /** PHPUnit calls `Guard\Watch` and nothing else does, so PHPUnit is what runs it here. */
    public function testWhatAVectorThatPassedReachedIsWritten(): void
    {
        $tools = \dirname(__DIR__);
        $record = self::file('what an earlier run left');
        $configuration = self::file(<<<XML
            <?xml version="1.0" encoding="UTF-8"?>
            <phpunit bootstrap="{$tools}/bootstrap.php" cacheResult="false">
              <extensions>
                <bootstrap class="Lunarlight\\Tools\\Guard\\Watch">
                  <parameter name="component" value="tools"/>
                  <parameter name="record" value="{$record}"/>
                </bootstrap>
              </extensions>
            </phpunit>
            XML);
        try {
            $run = proc_open(
                [PHP_BINARY, "{$tools}/vendor/bin/phpunit", '--configuration', $configuration, __DIR__ . '/guard/Watched.php'],
                [1 => ['pipe', 'w'], 2 => ['pipe', 'w']],
                $pipes,
            );
            self::assertIsResource($run);
            $said = stream_get_contents($pipes[1]) . stream_get_contents($pipes[2]);
            self::assertSame(1, proc_close($run), $said);
            self::assertStringContainsString('Tests: 4, Assertions: 7, Failures: 1', $said);
            self::assertSame(
                [self::watched('first/passes', 0), self::watched('third/passes', 0)],
                Reached::read($record),
            );
        } finally {
            unlink($record);
            unlink($configuration);
        }
    }

    /** @return array{vector: string, native: int, own: int} */
    private static function watched(string $vector, int $native, int $own = 0): array
    {
        return ['vector' => $vector, 'native' => $native, 'own' => $own];
    }

    private static function file(string $text): string
    {
        $path = tempnam(sys_get_temp_dir(), 'reached');
        self::assertIsString($path);
        file_put_contents($path, $text);

        return $path;
    }
}
