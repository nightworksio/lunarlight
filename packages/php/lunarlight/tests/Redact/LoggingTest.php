<?php

declare(strict_types=1);

namespace Lunarlight\Package\Tests\Redact;

use Error;
use Illuminate\Config\Repository;
use Illuminate\Container\Container;
use Illuminate\Contracts\Foundation\Application;
use Illuminate\Log\Logger as LaravelLogger;
use Lunarlight\Redact\Laravel\RedactServiceProvider;
use Lunarlight\Redact\Laravel\RedactsLogs;
use Lunarlight\Redact\Monolog\RedactingProcessor;
use Lunarlight\Redact\Redactor;
use Lunarlight\Redact\Rules;
use Monolog\Formatter\LineFormatter;
use Monolog\Handler\TestHandler;
use Monolog\Logger;
use Monolog\LogRecord;
use PHPUnit\Framework\TestCase;
use Psr\Log\NullLogger;
use RuntimeException;
use Throwable;

/** The adapters of redact to Monolog and Laravel, over the extension's redactor. */
final class LoggingTest extends TestCase
{
    public function testEveryPartOfARecordIsRedacted(): void
    {
        $handler = new TestHandler();
        $logger = new Logger('app', [$handler], [new RedactingProcessor()]);
        $logger->pushProcessor(static function (LogRecord $record): LogRecord {
            $record->extra['url'] = 'https://h/?token=abc';

            return $record;
        });
        $logger->error('password=hunter2', ['token' => ['a'], 'user' => 7]);

        $record = $handler->getRecords()[0];
        self::assertSame('password=[REDACTED]', $record->message);
        self::assertSame(['token' => '[REDACTED]', 'user' => 7], $record->context);
        self::assertSame(['url' => 'https://h/?token=[REDACTED]'], $record->extra);
    }

    public function testAProcessorRedactsByTheRedactorItIsGiven(): void
    {
        $handler = new TestHandler();
        $redactor = new Redactor(new Rules(marker: '<gone>', known: ['token' => 'opensesame']));
        new Logger('app', [$handler], [new RedactingProcessor($redactor)])->info('it is opensesame');

        self::assertSame('it is <gone>', $handler->getRecords()[0]->message);
    }

    public function testAThrowableStaysTheObjectItIsWithItsMessageAndItsArgumentsRedacted(): void
    {
        $ignored = ini_set('zend.exception_ignore_args', '0');
        try {
            $before = new RuntimeException('password=hunter2');
            $thrown = self::thrown('token=opensesame', $before);
        } finally {
            ini_set('zend.exception_ignore_args', (string) $ignored);
        }
        $handler = new TestHandler();
        new Logger('app', [$handler], [new RedactingProcessor()])
            ->error('it failed', ['exception' => $thrown, 'user' => 7]);

        $record = $handler->getRecords()[0];
        self::assertSame(['exception' => $thrown, 'user' => 7], $record->context);
        self::assertSame('it said token=[REDACTED]', $thrown->getMessage());
        self::assertSame('password=[REDACTED]', $before->getMessage());
        self::assertSame('token=[REDACTED]', $thrown->getTrace()[0]['args'][0] ?? null);
        self::assertSame(__FILE__, $thrown->getFile());
        $written = new LineFormatter()->includeStacktraces()->format($record);
        self::assertStringContainsString(RuntimeException::class, $written);
        self::assertStringNotContainsString('hunter2', $written);
        self::assertStringNotContainsString('opensesame', $written);
    }

    public function testAValueTheRedactorRefusesIsItsMarkerAndTheLogCallDoesNotThrow(): void
    {
        $handler = new TestHandler();
        $redactor = new Redactor(new Rules(marker: '<gone>'));
        new Logger('app', [$handler], [new RedactingProcessor($redactor)])
            ->info('many', ['many' => range(0, 1_000_000), 'user' => 7, 'url' => 'https://h/?token=abc']);

        self::assertSame(
            ['many' => '<gone>', 'user' => 7, 'url' => 'https://h/?token=<gone>'],
            $handler->getRecords()[0]->context,
        );
    }

    public function testAnErrorIsRedactedAsAnExceptionIs(): void
    {
        $error = new Error('password=hunter2');
        $handler = new TestHandler();
        new Logger('app', [$handler], [new RedactingProcessor()])->error('it failed', ['exception' => $error]);

        self::assertSame(['exception' => $error], $handler->getRecords()[0]->context);
        self::assertSame('password=[REDACTED]', $error->getMessage());
    }

    public function testTheArgumentsOfAFrameTheRedactorRefusesAreLeftOut(): void
    {
        $ignored = ini_set('zend.exception_ignore_args', '0');
        try {
            $thrown = self::thrownWith(range(0, 1_000_000));
        } finally {
            ini_set('zend.exception_ignore_args', (string) $ignored);
        }
        self::assertArrayHasKey('args', $thrown->getTrace()[0]);
        $handler = new TestHandler();
        new Logger('app', [$handler], [new RedactingProcessor()])->error('it failed', ['exception' => $thrown]);

        self::assertSame(['exception' => $thrown], $handler->getRecords()[0]->context);
        self::assertArrayNotHasKey('args', $thrown->getTrace()[0]);
    }

    /** A key is redacted as a text is, and two keys that come out the same leave the marker. */
    public function testKeysThatComeOutTheSameLeaveTheMarker(): void
    {
        $handler = new TestHandler();
        $redactor = new Redactor(new Rules(marker: '<gone>', known: ['token' => 'opensesame']));
        new Logger('app', [$handler], [new RedactingProcessor($redactor)])->info('two', [
            'x opensesame' => new RuntimeException('one'),
            'x <gone>' => new RuntimeException('two'),
            7 => new RuntimeException('three'),
        ]);

        $context = $handler->getRecords()[0]->context;
        self::assertSame(['x <gone>', 7], array_keys($context));
        self::assertSame('<gone>', $context['x <gone>']);
        self::assertInstanceOf(RuntimeException::class, $context[7]);
    }

    public function testTheProviderRedactsEveryChannelAndWithTheBoundRedactor(): void
    {
        $container = new Container();
        $config = new Repository(['logging' => ['channels' => [
            'single' => ['driver' => 'single', 'tap' => ['Theirs']],
            'stack' => ['driver' => 'stack', 'channels' => ['single']],
            'daily' => ['driver' => 'daily', 'tap' => 'Theirs'],
            'odd' => 'not a channel',
            'with.dot' => ['driver' => 'errorlog'],
        ]]]);
        $provider = self::provider($container);
        $provider->register();
        self::assertSame($container->make(Redactor::class), $container->make(Redactor::class));
        $provider->boot($config);
        // A configuration cached with the tap in it is booted over again.
        $provider->boot($config);
        self::assertSame(
            [
                'single' => ['driver' => 'single', 'tap' => [RedactsLogs::class, 'Theirs']],
                'stack' => ['driver' => 'stack', 'channels' => ['single']],
                'daily' => ['driver' => 'daily', 'tap' => [RedactsLogs::class, 'Theirs']],
                'odd' => 'not a channel',
                'with.dot' => ['driver' => 'errorlog', 'tap' => [RedactsLogs::class]],
            ],
            $config->get('logging.channels'),
        );

        $container = new Container();
        $container->instance(Redactor::class, new Redactor(new Rules(known: ['token' => 'ours'])));
        self::provider($container)->register();
        $handler = new TestHandler();
        $logger = new LaravelLogger(new Logger('app', [$handler]));
        $redacts = $container->make(RedactsLogs::class);
        $redacts($logger);
        $logger->info('this is ours');
        self::assertSame('this is [REDACTED]', $handler->getRecords()[0]->message);
    }

    public function testALoggerThatRedactsAlreadyIsNotTappedAgain(): void
    {
        // A stack runs the processors of its channels, which the channel's tap added: a tap of
        // the stack, as an older configuration holds, adds none of its own.
        $handler = new TestHandler();
        $single = new LaravelLogger(new Logger('single', [$handler]));
        $redacts = new RedactsLogs(new Redactor());
        $redacts($single);
        $redacts($single);
        $monolog = $single->getLogger();
        self::assertInstanceOf(Logger::class, $monolog);
        $stack = new LaravelLogger(new Logger('stack', $monolog->getHandlers(), $monolog->getProcessors()));
        $redacts($stack);

        $stacked = $stack->getLogger();
        self::assertInstanceOf(Logger::class, $stacked);
        self::assertCount(1, $monolog->getProcessors());
        self::assertCount(1, $stacked->getProcessors());
        $stack->info('password=hunter2');
        self::assertSame('password=[REDACTED]', $handler->getRecords()[0]->message);
    }

    /**
     * Each channel is read, those after one that was tapped already among them, and a tap is
     * found by its very name: `true` would equal any name.
     */
    public function testEveryChannelIsReadAndATapIsFoundByItsName(): void
    {
        $config = new Repository(['logging' => ['channels' => [
            'tapped' => ['driver' => 'single', 'tap' => [RedactsLogs::class]],
            'loose' => ['driver' => 'single', 'tap' => [true]],
        ]]]);
        self::provider(new Container())->boot($config);

        self::assertSame(
            [
                'tapped' => ['driver' => 'single', 'tap' => [RedactsLogs::class]],
                'loose' => ['driver' => 'single', 'tap' => [RedactsLogs::class, true]],
            ],
            $config->get('logging.channels'),
        );
    }

    public function testWhatHasNoChannelsAndWhatIsNoMonologIsLeft(): void
    {
        $config = new Repository(['logging' => []]);
        self::provider(new Container())->boot($config);
        self::assertSame(['logging' => []], $config->all());

        $logger = new LaravelLogger(new NullLogger());
        new RedactsLogs(new Redactor())($logger);
        self::assertInstanceOf(NullLogger::class, $logger->getLogger());
    }

    /** An exception said of `said`, made with it as the argument of a frame, after `before`. */
    private static function thrown(string $said, Throwable $before): RuntimeException
    {
        return new RuntimeException('it said ' . $said, 0, $before);
    }

    /**
     * An exception made in a frame whose argument is `values`.
     *
     * @param list<int> $values
     */
    private static function thrownWith(array $values): RuntimeException
    {
        return new RuntimeException('of ' . \count($values) . ' values');
    }

    /** The provider of an application that binds as `container` does. */
    private static function provider(Container $container): RedactServiceProvider
    {
        $app = self::createStub(Application::class);
        $app->method('singletonIf')->willReturnCallback($container->singletonIf(...));

        return new RedactServiceProvider($app);
    }
}
