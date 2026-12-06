<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Internal;

use Lunarlight\Bytes\Utf8;
use Lunarlight\Cassette\Answered;
use Lunarlight\Cassette\Cassette;
use SensitiveParameter;
use SensitiveParameterValue;

/**
 * What looks for known secrets, the gate a cassette passes before anyone is handed it.
 *
 * It has nothing in common with what removes them, and it reads a text in every way a secret may
 * have been written into it.
 *
 * @internal
 */
final readonly class Gate
{
    /** How often a text is decoded again: a secret escaped in JSON that is Base64 in JSON is three deep. */
    public const int DEPTH = 3;

    /** The secrets, as a list of their bytes, kept out of every trace and dump. */
    private SensitiveParameterValue $secrets;

    /** The length of the shortest, in bytes, or null where there is none. */
    private ?int $shortest;

    /** @param list<string> $secrets */
    public function __construct(#[SensitiveParameter] array $secrets)
    {
        $this->secrets = new SensitiveParameterValue($secrets);
        $this->shortest = $secrets === [] ? null : min(array_map(strlen(...), $secrets));
    }

    /** Whether `text` holds a secret, however it is written in it. */
    public function finds(#[SensitiveParameter] string $text): bool
    {
        return $this->shortest !== null && $this->within($text, $this->shortest, self::DEPTH);
    }

    /**
     * Each place in `cassette` that holds one of the secrets, or a credential in the clear.
     *
     * @return list<string>
     */
    public function check(Cassette $cassette): array
    {
        $found = [];
        foreach ($cassette->exchanges as $index => $exchange) {
            $request = $exchange->request;
            if ($this->finds($request->url())) {
                $found[] = "exchange {$index}, in the URL";
            }
            $messages = ['request' => [$request->headers(), $request->body()]];
            if ($exchange->answer instanceof Answered) {
                $messages['response'] = [$exchange->answer->headers(), $exchange->answer->body()];
            }
            foreach ($messages as $of => [$headers, $body]) {
                foreach ($headers as [$name, $value]) {
                    if ((Credentials::carries($name) && Credentials::masked($name, $value) !== $value)
                        || $this->finds("{$name}: {$value}")) {
                        $found[] = "exchange {$index}, in a header of the {$of}: {$name}";
                    }
                }
                $bytes = $body->bytes() ?? '';
                if (self::inClear($bytes) || $this->finds($bytes)) {
                    $found[] = "exchange {$index}, in the body of the {$of}";
                }
            }
        }

        return $found;
    }

    private function within(#[SensitiveParameter] string $text, int $shortest, int $depth): bool
    {
        if (array_any($this->secrets(), static fn(string $secret): bool => str_contains($text, $secret))) {
            return true;
        }

        return $depth > 0 && array_any(
            Readings::of($text, $shortest),
            fn(string $reading): bool => $this->within($reading, $shortest, $depth - 1),
        );
    }

    /** @return list<string> */
    private function secrets(): array
    {
        /** @var list<string> */
        return $this->secrets->getValue();
    }

    /** Whether `body` is JSON that tells of a header and holds its credential: `{"name": "Cookie", …}`. */
    private static function inClear(#[SensitiveParameter] string $body): bool
    {
        if (!Utf8::is($body)) {
            return false;
        }
        $told = Document::rewritten($body, new Told());

        return $told !== null && $told !== $body;
    }
}
