<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Ci\Ask;
use Lunarlight\Ci\Asking;
use Lunarlight\Ci\IdToken;
use Lunarlight\Ci\IdTokenError;
use Lunarlight\Ci\Log;
use Lunarlight\Http\Headers;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Json\Limits;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\Vector;
use Lunarlight\Tests\Support\VectorsTestCase;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;
use RuntimeException;

/**
 * The vectors of `vectors/ci/` the extension carries, `id-token/` and `json/`, answered by its
 * classes. What each holds is at the head of `crates/lunarlight-ci/tests/vectors.rs`.
 */
final class CiVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'ci';

    /**
     * What a job's variables say of its run, what it writes to its log and its summary, its
     * workflow and its CI's results service, which are Rust's alone (SPEC.md 2.3).
     */
    protected const array PASSED_OVER = [
        'action/', 'annotation/', 'continuing/', 'inert/', 'inline/', 'job/', 'log/', 'mask/', 'output/',
        'results/', 'summary/', 'uses/', 'workflow/',
    ];

    /** The kind of the vector being answered: the first directory of its case. */
    private string $kind = '';

    #[Override]
    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(string $path): void
    {
        $this->kind = Vector::kindOf(self::COMPONENT, $path);
        parent::testTheVectorIsAnswered($path);
    }

    protected function answer(Input $input): array
    {
        if ($this->kind === 'json') {
            $given = $input->object('limits');
            $limits = $given->has('bytes')
                ? new Limits()->bytes($given->number('bytes'))->depth($given->number('depth'))
                : null;

            return ['ok' => Log::inertJson($input->text('text'), $limits)];
        }
        try {
            return ['ok' => self::token($input)];
        } catch (IdTokenError $refused) {
            $places = ['most_bytes' => $refused->most, 'fault' => $refused->fault?->value];

            return ['error' => $refused->kind(), ...array_filter($places, static fn(mixed $at): bool => $at !== null)];
        }
    }

    /** @return array<string, mixed> the token a variable holds, or the request for one and its answer */
    private static function token(Input $input): array
    {
        $asked = $input->object('ask');
        $ask = new Ask($asked->maybe('audience'), $asked->maybe('variable'), $asked->maybe('service_connection'));
        $found = $input->has('github')
            ? self::held($input->object('github'), $ask)
            : IdToken::find(self::variables($input->any('variables')), $ask);
        if ($found instanceof Secret) {
            return ['held' => $found->expose()];
        }
        $shown = ['request' => self::request($found->request())];

        return $input->has('answer')
            ? [...$shown, 'token' => $found->read(self::response($input->object('answer')))->expose()]
            : $shown;
    }

    /** GitHub's request, of the address and the request token a caller holds itself. */
    private static function held(Input $github, Ask $ask): Asking
    {
        return Asking::github(new Secret($github->text('url')), new Secret($github->text('token')), $ask);
    }

    /** @return array<array-key, string> the job's variables, as `getenv()` answers them */
    private static function variables(mixed $given): array
    {
        self::assertIsObject($given);

        return array_map(
            static fn(mixed $value): string => \is_string($value) ? $value : throw new RuntimeException('no text'),
            (array) $given,
        );
    }

    /** @return array<string, mixed> a request as a vector writes one, every secret in full */
    private static function request(Request $request): array
    {
        $body = $request->payload()->expose();

        return [
            'method' => $request->method->value,
            'url' => $request->url()->expose(),
            'headers' => array_map(
                static fn(array $pair): string => "{$pair[0]}: {$pair[1]->expose()}",
                $request->headers()->pairs(),
            ),
            'body' => $body === '' ? null : $body,
        ];
    }

    /** The CI's answer a vector writes. */
    private static function response(Input $answer): Response
    {
        $headers = new Headers();
        foreach ($answer->list('headers') as $pair) {
            [$name, $value] = \is_array($pair) ? $pair : [null, null];
            self::assertIsString($name);
            self::assertIsString($value);
            $headers = $headers->with($name, $value);
        }

        return new Response(
            $answer->number('status'),
            $headers,
            $answer->maybe('body'),
            $answer->has('most_bytes') ? $answer->number('most_bytes') : null,
        );
    }
}
