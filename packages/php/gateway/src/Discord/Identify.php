<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Discord;

use Lunarlight\Json\Json;
use SensitiveParameter;
use ValueError;

/** How the bot names itself to Discord when it identifies. */
final readonly class Identify
{
    /** The most a count of 32 bits is, as Rust's `u32`. */
    private const int MOST_U32 = 0xFFFF_FFFF;

    /** The systems whose name in PHP is not the one Rust gives them, by their name in PHP. */
    private const array SYSTEMS = ['Darwin' => 'macos', 'WINNT' => 'windows', 'SunOS' => 'solaris'];

    /** @param ?array{int, int} $shard */
    private function __construct(
        private int $intents,
        #[SensitiveParameter]
        private string $os,
        #[SensitiveParameter]
        private string $browser,
        #[SensitiveParameter]
        private string $device,
        #[SensitiveParameter]
        private ?array $shard,
    ) {}

    /**
     * The bot, asking for the events of `intents`, Discord's bit field, as a library named
     * `lunarlight` on the operating system PHP runs on, in one shard.
     *
     * @throws ValueError where `intents` is below 0
     */
    public static function of(int $intents): self
    {
        if ($intents < 0) {
            throw new ValueError("the intents are a count, not {$intents}");
        }

        return new self($intents, self::system(), 'lunarlight', 'lunarlight', null);
    }

    /**
     * The same, naming the operating system, the library and the device as the caller says:
     * Discord shows none of them to anyone, and reads them for its own statistics.
     */
    public function properties(
        #[SensitiveParameter]
        string $os,
        #[SensitiveParameter]
        string $browser,
        #[SensitiveParameter]
        string $device,
    ): self {
        return new self($this->intents, $os, $browser, $device, $this->shard);
    }

    /** The same, as shard `id` of `count`, where `id` is below `count` and both fit 32 bits. */
    public function shard(int $id, int $count): ?self
    {
        return $id >= 0 && $count <= self::MOST_U32 && $id < $count
            ? new self($this->intents, $this->os, $this->browser, $this->device, [$id, $count])
            : null;
    }

    /** The intents it asks for. */
    public function intents(): int
    {
        return $this->intents;
    }

    /**
     * @internal The identification's data after its token: the intents, the properties and the
     * shard.
     */
    public function written(): string
    {
        $shard = $this->shard === null ? '' : ",\"shard\":[{$this->shard[0]},{$this->shard[1]}]";

        return ",\"intents\":{$this->intents},\"properties\":{\"os\":" . Json::quoted($this->os)
            . ',"browser":' . Json::quoted($this->browser) . ',"device":' . Json::quoted($this->device) . "}{$shard}}}";
    }

    /** The operating system PHP runs on, by the name Rust gives it. */
    private static function system(): string
    {
        return \array_key_exists(PHP_OS, self::SYSTEMS) ? self::SYSTEMS[PHP_OS] : strtolower(PHP_OS);
    }
}
