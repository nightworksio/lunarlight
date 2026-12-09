<?php

declare(strict_types=1);

namespace Lunarlight\Redact;

use Closure;
use LogicException;
use Lunarlight\Bytes\Extension;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Native\Redact\Gate as NativeGate;
use Lunarlight\Redact\Internal\Layers;
use Lunarlight\Secret\Secret;
use SensitiveParameter;
use SensitiveParameterValue;

/**
 * What looks for known secrets: the gate a text passes before anyone is handed it.
 *
 * A redactor removes what it knows, and what it does not know stays. So a text that must not
 * hold a secret is checked once more, for the secrets the caller holds, before it is written.
 * The gate shares no code with the {@see Redactor}: a fault in what removes a secret must not
 * also hide it.
 *
 * It reads a text as it is, and as JSON, a URL, a form, XML and HTML, Base64 in either alphabet
 * and hexadecimal write one, each of them as many as {@see self::MOST_LAYERS} deep. A secret it
 * was not given, in a place nothing tells of, it does not find: it answers for the secrets it
 * holds.
 *
 * Dumping it says how many secrets it holds, and none of them, and it is not serialised.
 *
 * Where ext-lunarlight of this version is loaded, the extension's gate reads a text, and the
 * code here reads none, unless a secret is not UTF-8: the extension's secrets are text, and the
 * code here looks for bytes. The proof that a text was checked is made here either way.
 */
final readonly class Gate
{
    /**
     * How often a text is decoded again, and read once more: a secret that is escaped in JSON
     * that is Base64 in JSON is three deep.
     */
    public const int MOST_LAYERS = 3;

    /** The values, as a list of texts, unless the extension reads a text. */
    private ?SensitiveParameterValue $secrets;

    private ?NativeGate $native;

    private int $count;

    /** The length of the shortest, in bytes, or 0 where there is none. */
    private int $shortest;

    /**
     * A gate for `secrets`. A blank one is left out: it is in every text.
     *
     * @throws InvalidRule of kind `known`, where ext-lunarlight reads a text and the secrets are
     *                     too many, or too long, for it to look for at once
     */
    public function __construct(Secret ...$secrets)
    {
        $values = [];
        foreach ($secrets as $secret) {
            if (!Spelling::blank($secret->expose())) {
                $values[] = $secret->expose();
            }
        }
        $this->count = \count($values);
        $this->shortest = $values === [] ? 0 : min(array_map(\strlen(...), $values));
        if (Extension::answers('redact') && array_all($values, Utf8::is(...))) {
            $this->native = new NativeGate($values);
            $this->secrets = null;

            return;
        }
        $this->native = null;
        $this->secrets = new SensitiveParameterValue($values);
    }

    /** Whether `text` holds a secret, however it is written in it. */
    public function finds(#[SensitiveParameter] string $text): bool
    {
        if ($this->native !== null) {
            return $this->native->finds($text);
        }
        /** @var list<string> $secrets */
        $secrets = $this->secrets?->getValue();

        return $this->count > 0 && Layers::within($secrets, $this->shortest, $text, self::MOST_LAYERS);
    }

    /**
     * `text`, as checked: the proof that the gate found no secret in it.
     *
     * @throws Leak where it holds one, which says nothing of which or where
     */
    public function check(#[SensitiveParameter] string $text): Checked
    {
        if ($this->finds($text)) {
            throw new Leak();
        }
        $made = Closure::bind(static fn(
            #[SensitiveParameter]
            string $text,
        ): Checked => new Checked($text), null, Checked::class);

        return $made($text);
    }

    /**
     * `text` as `redactor` writes it, and then checked: what a caller that writes a text where
     * others read it does.
     *
     * @throws Leak where the redactor left a secret in it
     */
    public function redacted(Redactor $redactor, #[SensitiveParameter] string $text): Checked
    {
        return $this->check($redactor->text($text));
    }

    /** @return array{secrets: int} */
    public function __debugInfo(): array
    {
        return ['secrets' => $this->count];
    }

    /** @return never */
    public function __serialize(): array
    {
        throw new LogicException('a gate is not serialised: it holds secrets');
    }

    /** @param array<mixed> $data */
    public function __unserialize(#[SensitiveParameter] array $data): never
    {
        throw new LogicException('a gate is not unserialised: make it with the secrets it holds');
    }
}
