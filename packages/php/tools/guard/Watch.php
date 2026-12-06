<?php

declare(strict_types=1);

namespace Lunarlight\Tools\Guard;

use Lunarlight\Native\Guard;
use Lunarlight\Tools\Package;
use Lunarlight\Tools\Reached;
use PHPUnit\Event\Code\Test;
use PHPUnit\Event\Code\TestMethod;
use PHPUnit\Event\Test\Passed;
use PHPUnit\Event\Test\PassedSubscriber;
use PHPUnit\Event\Test\Prepared;
use PHPUnit\Event\Test\PreparedSubscriber;
use PHPUnit\Runner\Extension\Extension;
use PHPUnit\Runner\Extension\Facade;
use PHPUnit\Runner\Extension\ParameterCollection;
use PHPUnit\TextUI\Configuration\Configuration;

/**
 * Writes, for each vector that passed, what it reached: {@see Reached} says what that has
 * to be. `run.sh` names it in the configuration of a guard run, with the package's
 * directory as `component` and the file to write as `record`.
 *
 * It is PHPUnit's to call and holds no decision of its own, so it is not in `src/`, whose
 * every line a test runs: `ReachedTest` runs it as PHPUnit does, in a PHPUnit of its own.
 */
final class Watch implements Extension
{
    /** The package's namespace below `Lunarlight\`, as `Redact`. */
    private string $component = '';

    private string $record = '';

    /** @var array<string, int> */
    private array $before = [];

    public function bootstrap(Configuration $configuration, Facade $facade, ParameterCollection $parameters): void
    {
        foreach (Package::all() as $package) {
            if ($package->component === $parameters->get('component')) {
                $this->component = explode('\\', (string) array_key_first($package->namespaces()))[1];
            }
        }
        $this->record = $parameters->get('record');
        file_put_contents($this->record, '');
        $facade->registerSubscribers(
            new class ($this) implements PreparedSubscriber {
                public function __construct(private readonly Watch $watch) {}

                public function notify(Prepared $event): void
                {
                    $this->watch->prepared();
                }
            },
            new class ($this) implements PassedSubscriber {
                public function __construct(private readonly Watch $watch) {}

                public function notify(Passed $event): void
                {
                    $this->watch->passed($event->test());
                }
            },
        );
    }

    /** A test is about to run: what was called until here is not its doing. */
    public function prepared(): void
    {
        $this->before = self::calls();
    }

    /** A test passed: what it reached is written, where it answered a vector. */
    public function passed(Test $test): void
    {
        $vector = self::vector($test);
        if ($vector !== null) {
            $reached = Reached::between($this->component, $this->before, self::calls());
            file_put_contents($this->record, Reached::line($vector, ...$reached), FILE_APPEND);
        }
    }

    /**
     * The calls the guard build counted, and none where the extension is not loaded: no
     * call reached it then.
     *
     * @return array<string, int>
     */
    private static function calls(): array
    {
        return class_exists(Guard::class, false) ? Guard::calls() : [];
    }

    /** The name of the vector a test answered, if it answered one. */
    private static function vector(Test $test): ?string
    {
        if (!$test instanceof TestMethod || !$test->testData()->hasDataFromDataProvider()) {
            return null;
        }

        return (string) $test->testData()->dataFromDataProvider()->dataSetName();
    }
}
