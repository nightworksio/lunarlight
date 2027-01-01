<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use Lunarlight\Http\Base;
use Lunarlight\Http\Csp;
use Lunarlight\Http\CspDirective;
use Lunarlight\Http\CspSource;
use Lunarlight\Http\HostName;
use Lunarlight\Http\Nonce;
use Lunarlight\Http\OpenerPolicy;
use Lunarlight\Http\Plain;
use Lunarlight\Http\Quota;
use Lunarlight\Http\Referrer;
use Lunarlight\Http\ResourcePolicy;
use Lunarlight\Http\Retirement;
use Lunarlight\Http\RetirementError;
use Lunarlight\Http\SecurityHeaders;
use Lunarlight\Http\SecurityPart;
use RuntimeException;
use ValueError;

/**
 * What the classes of `Lunarlight\Http\` answer the vectors of what a server writes beside a body,
 * as the crate's own runner answers them: the security headers of an answer, the fields of a limit,
 * and a route's retirement.
 */
final class HttpWritten
{
    /** The kinds of case answered here, by how a case's name starts. */
    private const array KINDS = ['security/write/', 'quota/policy/', 'quota/standing/', 'retirement/write/'];

    /** Whether `case` is of one of {@see self::KINDS}. */
    public static function answers(string $case): bool
    {
        return array_any(self::KINDS, static fn(string $kind): bool => str_starts_with($case, $kind));
    }

    /**
     * What the case `case` answers, as the vector holds it.
     *
     * @return array<string, mixed>
     */
    public static function answer(string $case, Input $input): array
    {
        if (str_starts_with($case, 'security/')) {
            try {
                return ['ok' => self::security($input->object('security'))];
            } catch (ValueError) {
                // The extension refuses a name its grammar does not hold as PHP refuses any
                // argument, by a `ValueError`, where the crate names the kind `name`; every
                // other value a case gives is one the extension takes.
                return ['error' => 'name'];
            }
        }
        if (str_starts_with($case, 'retirement/')) {
            return self::retirement($input->object('retirement'));
        }
        $quotas = array_map(
            static fn(Input $limit): Quota => new Quota(
                $limit->text('name'),
                $limit->number('count'),
                $limit->has('window') ? $limit->number('window') : null,
            ),
            $input->objects('limits'),
        );

        return ['ok' => str_starts_with($case, 'quota/policy/')
            ? Quota::policies($quotas)
            : Quota::standings($quotas)];
    }

    /** @return list<array{string, string}> the headers a case writes */
    private static function security(Input $input): array
    {
        // Read before anything is made, as a name that is none is refused there.
        $encrypted = $input->any('encrypted') === true;
        $headers = SecurityHeaders::strict();
        if ($input->has('csp')) {
            $headers = $headers->csp(self::policy($input->list('csp')));
        }
        if ($input->has('hsts')) {
            $hsts = $input->object('hsts');
            $seconds = $hsts->number('max_age');
            $headers = $hsts->any('subdomains') === true
                ? $headers->hstsWithSubdomains($seconds)
                : $headers->hsts($seconds);
        }
        if ($input->has('referrer')) {
            $headers = $headers->referrer(Referrer::from($input->text('referrer')));
        }
        if ($input->has('framing')) {
            $headers = self::framed($headers, $input->list('framing'));
        }
        if ($input->has('opener')) {
            $headers = $headers->opener(OpenerPolicy::from($input->text('opener')));
        }
        if ($input->has('resource')) {
            $headers = $headers->resource(ResourcePolicy::from($input->text('resource')));
        }
        foreach ($input->list('permissions') as $permission) {
            $headers = self::allowing($headers, self::pair($permission, 'a feature and who may use it'));
        }
        foreach ($input->list('reporting') as $endpoint) {
            [$group, $url] = self::pair($endpoint, 'a group and its endpoint');
            if (!\is_string($url)) {
                throw new RuntimeException('an endpoint is a URL');
            }
            $headers = $headers->reportingTo($group, Base::endpoint($url, Plain::Refused));
        }
        foreach ($input->texts('without') as $part) {
            $headers = $headers->without(SecurityPart::from($part));
        }
        $drawn = $input->maybe('nonce');
        $nonce = $drawn === null ? null : Nonce::fromRandom(self::bytes($drawn));

        return $headers->write($encrypted, $nonce);
    }

    /** @param list<mixed> $directives each its name and its sources */
    private static function policy(array $directives): Csp
    {
        $policy = Csp::none();
        foreach ($directives as $directive) {
            if (!\is_array($directive) || !\is_string($directive[0] ?? null) || !\is_array($directive[1] ?? null)) {
                throw new RuntimeException('a directive is a name and its sources');
            }
            $values = array_values($directive[1]);
            $policy = match ($directive[0]) {
                'upgrade-insecure-requests' => $policy->upgradingInsecureRequests(),
                'require-trusted-types-for' => $policy->requiringTrustedTypes(),
                'trusted-types' => $policy->trustedTypes(array_map(
                    static fn(mixed $name): string => \is_string($name)
                        ? $name
                        : throw new RuntimeException('a policy is named by a text'),
                    $values,
                )),
                'report-to' => $policy->reportTo(\is_string($values[0] ?? null)
                    ? $values[0]
                    : throw new RuntimeException('a policy reports to one group')),
                default => $policy->set(
                    CspDirective::from($directive[0]),
                    array_map(self::source(...), $values),
                ),
            };
        }

        return $policy;
    }

    /**
     * The two of `pair`: a name, and what a case says of it.
     *
     * @return array{string, mixed}
     */
    private static function pair(mixed $pair, string $what): array
    {
        if (!\is_array($pair) || !\is_string($pair[0] ?? null) || !\array_key_exists(1, $pair)) {
            throw new RuntimeException("{$what} is a pair");
        }

        return [$pair[0], $pair[1]];
    }

    /**
     * `headers` with a feature used as a case says: by anyone where it is `*`, by nobody where it
     * is empty, and otherwise by `self` and the hosts besides.
     *
     * @param array{string, mixed} $permission
     */
    private static function allowing(SecurityHeaders $headers, array $permission): SecurityHeaders
    {
        [$feature, $allowlist] = $permission;

        return match (true) {
            $allowlist === '*' => $headers->allowingAnyone($feature),
            $allowlist === [] => $headers->allowingNobody($feature),
            \is_array($allowlist) && ($allowlist[0] ?? null) === 'self' => $headers->allowingOwnOrigin(
                $feature,
                array_map(
                    static fn(mixed $host): HostName => HostName::of(\is_string($host)
                        ? $host
                        : throw new RuntimeException('a host is a name')),
                    \array_slice($allowlist, 1),
                ),
            ),
            default => throw new RuntimeException('who may use a feature is *, nobody or self and hosts'),
        };
    }

    /** The source a case writes: a word, or an object of what it names. */
    private static function source(mixed $written): CspSource
    {
        if (\is_string($written)) {
            return match ($written) {
                'self' => CspSource::ownOrigin(),
                'https' => CspSource::https(),
                'data' => CspSource::data(),
                'blob' => CspSource::blob(),
                'nonce' => CspSource::nonce(),
                'strict-dynamic' => CspSource::strictDynamic(),
                'wasm-unsafe-eval' => CspSource::wasmUnsafeEval(),
                'unsafe-inline' => CspSource::unsafeInline(),
                'unsafe-eval' => CspSource::unsafeEval(),
                default => throw new RuntimeException("{$written} is no source"),
            };
        }
        $named = Input::of('source', $written);

        return match (true) {
            $named->has('sha256') => CspSource::sha256(self::bytes($named->text('sha256'))),
            $named->has('sha384') => CspSource::sha384(self::bytes($named->text('sha384'))),
            $named->has('sha512') => CspSource::sha512(self::bytes($named->text('sha512'))),
            $named->has('under') => CspSource::under(HostName::of($named->text('under'))),
            default => CspSource::host(
                HostName::of($named->text('host')),
                $named->has('port') ? $named->number('port') : null,
            ),
        };
    }

    /** @param list<mixed> $framing nobody where it is empty, `self`, or hosts */
    private static function framed(SecurityHeaders $headers, array $framing): SecurityHeaders
    {
        return match ($framing) {
            [] => $headers->framedByNobody(),
            ['self'] => $headers->framedByOwnPages(),
            default => $headers->framedBy(array_map(
                static fn(mixed $host): HostName => HostName::of(Input::of('host', $host)->text('host')),
                $framing,
            )),
        };
    }

    /** @return array<string, mixed> the headers of a route that is going, or the refusal's kind */
    private static function retirement(Input $input): array
    {
        $successor = $input->maybe('successor');
        $documentation = $input->maybe('documentation');
        try {
            $route = Retirement::read($input->text('since'), $input->maybe('sunset'));
            $route = $successor === null ? $route : $route->followedBy($successor);
            $route = $documentation === null ? $route : $route->explainedAt($documentation);

            return ['ok' => $route->write()];
        } catch (RetirementError $refused) {
            return ['error' => $refused->kind()];
        }
    }

    /** The bytes the hexadecimal `written` writes. */
    private static function bytes(string $written): string
    {
        $bytes = hex2bin($written);

        return $bytes === false ? throw new RuntimeException("{$written} is no hexadecimal") : $bytes;
    }
}
