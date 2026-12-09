<?php

declare(strict_types=1);

namespace Lunarlight\Tools\Tests;

use Lunarlight\Tools\Files;
use Lunarlight\Tools\Vector;
use PHPUnit\Framework\ExpectationFailedException;
use PHPUnit\Framework\TestCase;

final class VectorsTestCaseTest extends TestCase
{
    public function testEveryVectorOfTheComponentIsRun(): void
    {
        self::assertSame(Vector::paths('redact'), Runner::vectors());
    }

    public function testARunnerThatRunsNoCaseHasNoKind(): void
    {
        self::assertSame('', new Runner('testTheVectorIsAnswered')->kindOfItsCase());
    }

    public function testARunnerKnowsItsCaseSKindByTheCaseSFirstDirectory(): void
    {
        $runner = new Runner('testTheVectorIsAnswered');
        $runner->setData('keys', [Files::repository('vectors/redact') . '/keys/a-case.json']);
        self::assertSame('keys', $runner->kindOfItsCase());
    }

    public function testAVectorIsAnsweredAndAllOfItRead(): void
    {
        self::assertNull(self::failure('{"input": {"text": "a"}, "expect": {"ok": "a"}}'));
        self::assertNotNull(self::failure('{"input": {"text": "a"}, "expect": {"ok": "b"}}'));
        self::assertStringContainsString(
            'does not know how to read',
            (string) self::failure('{"input": {"text": "a", "more": 1}, "expect": {"ok": "a"}}'),
        );
    }

    private static function failure(string $json): ?string
    {
        $path = tempnam(sys_get_temp_dir(), 'vector');
        self::assertIsString($path);
        try {
            file_put_contents($path, $json);
            new Runner('testTheVectorIsAnswered')->testTheVectorIsAnswered($path);

            return null;
        } catch (ExpectationFailedException $failed) {
            return $failed->getMessage();
        } finally {
            unlink($path);
        }
    }
}
