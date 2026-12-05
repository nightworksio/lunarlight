<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Tests;

use Illuminate\Config\Repository;
use Illuminate\Container\Container;
use Illuminate\Contracts\Foundation\Application;
use Illuminate\Log\Logger as LaravelLogger;
use Lunarlight\Redact\Laravel\RedactServiceProvider;
use Lunarlight\Redact\Laravel\RedactsLogs;
use Lunarlight\Redact\Monolog\RedactingProcessor;
use Lunarlight\Redact\Redactor;
use Monolog\Handler\TestHandler;
use Monolog\Logger;
use PHPUnit\Framework\TestCase;
use Psr\Log\NullLogger;

final class LoggingTest extends TestCase
{
    public function testEveryPartOfARecordIsRedacted(): void
    {
        $handler = new TestHandler();
        $logger = new Logger('app', [$handler], [new RedactingProcessor()]);
        $logger->pushProcessor(static function ($record) {
            $record->extra['url'] = 'https://h/?token=abc';

            return $record;
        });
        $logger->error('password=hunter2', ['token' => ['a'], 'user' => 7]);

        $record = $handler->getRecords()[0];
        self::assertSame('password=[REDACTED]', $record->message);
        self::assertSame(['token' => '[REDACTED]', 'user' => 7], $record->context);
        self::assertSame(['url' => 'https://h/?token=[REDACTED]'], $record->extra);
    }

    public function testTheProviderRedactsEveryChannelAndWithTheBoundRedactor(): void
    {
        $container = new Container();
        $config = new Repository(['logging' => ['channels' => [
            'single' => ['driver' => 'single', 'tap' => ['Theirs']],
            'stack' => ['driver' => 'stack'],
            'daily' => ['driver' => 'daily', 'tap' => 'Theirs'],
        ]]]);
        $provider = self::provider($container);
        $provider->register();
        self::assertSame($container->make(Redactor::class), $container->make(Redactor::class));
        $provider->boot($config);
        self::assertSame([RedactsLogs::class, 'Theirs'], $config->get('logging.channels.single.tap'));
        self::assertSame([RedactsLogs::class], $config->get('logging.channels.stack.tap'));
        self::assertSame([RedactsLogs::class, 'Theirs'], $config->get('logging.channels.daily.tap'));

        $container = new Container();
        $container->instance(Redactor::class, new Redactor(known: ['ours']));
        self::provider($container)->register();
        $handler = new TestHandler();
        $logger = new LaravelLogger(new Logger('app', [$handler]));
        $container->make(RedactsLogs::class)($logger);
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

    /** The provider of an application that binds as `container` does. */
    private static function provider(Container $container): RedactServiceProvider
    {
        $app = self::createStub(Application::class);
        $app->method('singletonIf')->willReturnCallback($container->singletonIf(...));

        return new RedactServiceProvider($app);
    }
}
