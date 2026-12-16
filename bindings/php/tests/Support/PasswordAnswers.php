<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use Lunarlight\Crypto\Hashing;
use Lunarlight\Crypto\PasswordHash;
use Lunarlight\Crypto\PasswordLimits;
use Lunarlight\Secret\Secret;
use RuntimeException;

/**
 * What the classes of `Lunarlight\Crypto\` answer the vectors of `password/make/` and
 * `password/check/`, as the crate's own runner answers them: a hash made checks the password it was
 * made of and not another and is read back as itself, and a hash read is written back as it was.
 */
final class PasswordAnswers
{
    /** The kinds of case answered here, by how a case's name starts. */
    public const array KINDS = ['password/'];

    /** What the case `case` of one of {@see self::KINDS} answers. */
    public static function answer(string $case, Input $input): mixed
    {
        return match (true) {
            str_starts_with($case, 'password/make/') => self::make($input),
            str_starts_with($case, 'password/check/') => self::check($input),
            default => throw new RuntimeException("no kind of case {$case}"),
        };
    }

    /**
     * The hash `password/make/` makes, held to the floor unless the case says `below_floor`. Another
     * password differs at its start: bcrypt checks the first 72 bytes alone, so one that differs past
     * them would check.
     */
    private static function make(Input $input): string
    {
        $password = new Secret($input->text('password'));
        $hashing = self::hashing($input->object('hashing'));
        $below = $input->has('below_floor') && $input->any('below_floor') === true;
        $salt = Decoded::hex($input->text('salt'));
        $made = PasswordHash::salted($below ? $hashing->belowFloor() : $hashing, $password, $salt);
        \assert($made->verifies($password) && !$made->verifies(new Secret(".{$input->text('password')}")));
        $written = $made->written()->expose();
        $again = PasswordHash::read($written, null, $hashing->iterations());
        \assert($again->sameAs($made) && $made->sameAs($again), 'a hash made is read back as itself');

        return $written;
    }

    /**
     * How the hash `password/check/` reads was made, whether its password checks against it, and
     * the hash written back.
     *
     * @return array{hashing: array<string, int|string>, verifies: bool, written: string}
     */
    private static function check(Input $input): array
    {
        $limits = new PasswordLimits();
        $iterations = null;
        if ($input->has('reading')) {
            $reading = $input->object('reading');
            $moved = [
                'memory' => static fn(PasswordLimits $at, int $memory): PasswordLimits => $at->memory($memory),
                'passes' => static fn(PasswordLimits $at, int $passes): PasswordLimits => $at->passes($passes),
                'lanes' => static fn(PasswordLimits $at, int $lanes): PasswordLimits => $at->lanes($lanes),
                'cost' => static fn(PasswordLimits $at, int $cost): PasswordLimits => $at->cost($cost),
            ];
            foreach ($moved as $bound => $move) {
                if ($reading->has($bound)) {
                    $limits = $move($limits, $reading->number($bound));
                }
            }
            $iterations = $reading->has('qt_iterations') ? $reading->number('qt_iterations') : null;
        }
        $password = new Secret($input->text('password'));
        $read = PasswordHash::read($input->text('written'), $limits, $iterations);

        return [
            'hashing' => self::described($read->hashing()),
            'verifies' => $read->verifies($password),
            'written' => $read->written()->expose(),
        ];
    }

    /** How a vector says a password is hashed. */
    private static function hashing(Input $hashing): Hashing
    {
        return match ($hashing->text('name')) {
            'argon2id' => Hashing::argon2id(
                $hashing->number('memory'),
                $hashing->number('passes'),
                $hashing->number('lanes'),
            ),
            'bcrypt' => Hashing::bcrypt($hashing->number('cost')),
            'qt-pbkdf2-sha512' => Hashing::qtPbkdf2Sha512($hashing->number('iterations')),
            default => throw new RuntimeException("{$hashing->text('name')} is no hashing this runner knows"),
        };
    }

    /**
     * `hashing` as a vector writes it.
     *
     * @return array<string, int|string>
     */
    private static function described(Hashing $hashing): array
    {
        $parameters = [
            'memory' => $hashing->memory(),
            'passes' => $hashing->passes(),
            'lanes' => $hashing->lanes(),
            'cost' => $hashing->cost(),
            'iterations' => $hashing->iterations(),
        ];

        return ['name' => $hashing->name(), ...array_filter($parameters, static fn(?int $at): bool => $at !== null)];
    }
}
