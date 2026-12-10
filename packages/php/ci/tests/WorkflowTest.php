<?php

declare(strict_types=1);

namespace Lunarlight\Ci\Tests;

use Lunarlight\Ci\Workflow\Access;
use Lunarlight\Ci\Workflow\ActionFile;
use Lunarlight\Ci\Workflow\Permissions;
use Lunarlight\Ci\Workflow\Used;
use Lunarlight\Ci\Workflow\Uses;
use Lunarlight\Ci\Workflow\UsesError;
use Lunarlight\Ci\Workflow\UsesKind;
use Lunarlight\Ci\Workflow\Workflow;
use Lunarlight\Ci\Workflow\WorkflowError;
use Lunarlight\Problem\Code;
use Lunarlight\Yaml\YamlError;
use PHPUnit\Framework\TestCase;

/** What the vectors do not show of a workflow read: its accessors, its dump, and how each refusal is explained. */
final class WorkflowTest extends TestCase
{
    private const string WORKFLOW = <<<'YAML'
        name: build
        on:
          push:
            tags: [v*]
        permissions: read-all
        jobs:
          a:
            uses: acme/ci/.github/workflows/b.yml@v1
          c:
            steps:
              - uses: actions/checkout@8e5e7e5ab8b370d6c329ec480221332ada57f0ab
              - run: make
              - uses: actions/setup-node
        YAML;

    private static function code(): Code
    {
        return Code::declare('https://acme.example/errors', 'ACME-1', 422, 'Not read', 'Read it again.');
    }

    public function testEveryUsesIsFoundInOrderAndWhatIsReadIsShownByItsCounts(): void
    {
        $workflow = Workflow::read(self::WORKFLOW);
        self::assertSame(
            [
                ['acme/ci/.github/workflows/b.yml@v1', 8, false],
                ['actions/checkout@8e5e7e5ab8b370d6c329ec480221332ada57f0ab', 11, true],
                ['actions/setup-node', 13, false],
            ],
            array_map(static fn(Used $used): array => [$used->text, $used->line, $used->pinned()], $workflow->uses()),
        );
        self::assertSame(['name' => 'build', 'triggers' => 1, 'jobs' => 2], $workflow->__debugInfo());
        self::assertSame(['v*'], $workflow->triggers[0]->filter('tags'));
        self::assertNull($workflow->triggers[0]->filter('branches'));
        self::assertSame(Access::Read, $workflow->permissions?->access('contents'));
        self::assertInstanceOf(UsesError::class, $workflow->jobs[1]->steps[2]->uses?->uses);
    }

    public function testAWorkflowOfManyStepsIsReadInTimeLinearInItsLength(): void
    {
        $steps = str_repeat("      - uses: actions/checkout@v4\r\n", 5_000);
        $workflow = Workflow::read("on: push\r\njobs:\r\n  a:\r\n    runs-on: x\r\n    steps:\r\n{$steps}");
        $uses = $workflow->uses();
        self::assertSame([5_000, 6, 5_005], [\count($uses), $uses[0]->line, $uses[4_999]->line]);
    }

    public function testPermissionsGiveEachScopeItsAccess(): void
    {
        self::assertSame(Access::Write, new Permissions('write-all')->access('contents'));
        $named = new Permissions(null, [['contents', Access::Read], ['id-token', Access::Write]]);
        self::assertSame(Access::Write, $named->access('id-token'));
        self::assertSame(Access::None, $named->access('issues'));
    }

    public function testAnImageIsPinnedByItsDigestAlone(): void
    {
        $digest = 'sha256:' . str_repeat('ab', 32);
        self::assertSame($digest, Uses::read("docker://alpine@{$digest}")->digest());
        self::assertNull(Uses::read('docker://alpine')->digest());
        self::assertNull(Uses::read('actions/checkout@v4')->digest());
        self::assertTrue(Uses::read('./')->pinned());
    }

    public function testARefusedUsesIsExplained(): void
    {
        $error = new UsesError(UsesKind::Malformed);
        $problem = $error->explain(self::code());
        self::assertSame('A uses: names nothing a runner runs.', $problem->what);
        self::assertSame('uses is not owner/repository[/path]@ref, ./path or docker://image', $problem->detail);
    }

    public function testAWorkflowNotReadIsExplainedByWhyAndKeepsYamlsRefusal(): void
    {
        try {
            Workflow::read("jobs: []\n");
            self::fail('jobs are a mapping');
        } catch (WorkflowError $shape) {
            self::assertSame('line 1: a value is not in the shape a runner reads a workflow in', $shape->getMessage());
            self::assertStringStartsWith('Write the value', $shape->explain(self::code())->todo);
            self::assertNull($shape->getPrevious());
        }
        try {
            Workflow::read("a: &a {x: 1}\n<<: *a\n");
            self::fail('a merge key is refused');
        } catch (WorkflowError $yaml) {
            self::assertSame(['merge_key', 2], [$yaml->kind, $yaml->textLine]);
            self::assertStringStartsWith('line 2: ', $yaml->getMessage());
            self::assertInstanceOf(YamlError::class, $yaml->getPrevious());
            self::assertStringStartsWith('Write the file as YAML', $yaml->explain(self::code())->todo);
            self::assertSame('A workflow could not be read.', $yaml->explain(self::code())->what);
        }
    }

    public function testACompositeActionGivesEachUsesOfItsSteps(): void
    {
        $text = "name: setup\nruns:\n  using: composite\n  steps:\n    - uses: a/b@v1\n    - run: make\n"
            . "    - uses: ./inner\n";
        $action = ActionFile::read($text);
        self::assertSame(
            [['a/b@v1', 5], ['./inner', 7]],
            array_map(static fn(Used $used): array => [$used->text, $used->line], $action->uses()),
        );
        self::assertSame(['name' => 'setup', 'using' => 'composite', 'steps' => 3], $action->__debugInfo());
        try {
            ActionFile::read("name: a\n");
            self::fail('an action runs something');
        } catch (WorkflowError $error) {
            self::assertSame(['shape', 1], [$error->kind, $error->textLine]);
        }
    }
}
