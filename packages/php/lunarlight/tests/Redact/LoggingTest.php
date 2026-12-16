<?php

declare(strict_types=1);

namespace Lunarlight\Package\Tests\Redact;

use Illuminate\Config\Repository;
use Illuminate\Container\Container;
use Illuminate\Contracts\Foundation\Application;
use Illuminate\Log\Logger as LaravelLogger;
use Lunarlight\Redact\Laravel\RedactServiceProvider;
use Lunarlight\Redact\Laravel\RedactsLogs;
use Lunarlight\Redact\Monolog\RedactingProcessor;
use Lunarlight\Redact\Redactor;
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
        $redactor = new Redactor(marker: '<gone>', known: ['token' => 'opensesame']);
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
        $redactor = new Redactor(marker: '<gone>');
        new Logger('app', [$handler], [new RedactingProcessor($redactor)])
            ->info('many', ['many' => range(0, 1_000_000), 'user' => 7, 'url' => 'https://h/?token=abc']);

        self::assertSame(
            ['many' => '<gone>', 'user' => 7, 'url' => 'https://h/?token=<gone>'],
            $handler->getRecords()[0]->context,
        );
    }

    public function testTheProviderRedactsEveryChannelAndWithTheBoundRedactor(): void
    {
        $container = new Container();
        $config = new Repository(['logging' => ['channels' => [
            'single' => ['driver' => 'single', 'tap' => ['Theirs']],
            'stack' => ['driver' => 'stack'],
            'daily' => ['driver' => 'daily', 'tap' => 'Theirs'],
            'odd' => 'not a channel',
        ]]]);
        $provider = self::provider($container);
        $provider->register();
        self::assertSame($container->make(Redactor::class), $container->make(Redactor::class));
        $provider->boot($config);
        self::assertSame([RedactsLogs::class, 'Theirs'], $config->get('logging.channels.single.tap'));
        self::assertSame([RedactsLogs::class], $config->get('logging.channels.stack.tap'));
        self::assertSame([RedactsLogs::class, 'Theirs'], $config->get('logging.channels.daily.tap'));

        $container = new Container();
        $container->instance(Redactor::class, new Redactor(known: ['token' => 'ours']));
        self::provider($container)->register();
        $handler = new TestHandler();
        $logger = new LaravelLogger(new Logger('app', [$handler]));
        $redacts = $container->make(RedactsLogs::class);
        $redacts($logger);
        $logger->info('this is ours');
        self::assertSame('this is [REDACTED]', $handler->getRecords()[0]->message);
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

    /** The provider of an application that binds as `container` does. */
    private static function provider(Container $container): RedactServiceProvider
    {
        $app = self::createStub(Application::class);
        $app->method('singletonIf')->willReturnCallback($container->singletonIf(...));

        return new RedactServiceProvider($app);
    }
}
