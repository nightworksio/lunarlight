<?php

declare(strict_types=1);

namespace Lunarlight\OAuth\Vendors\Microsoft;

use Lunarlight\Bytes\Lists;
use Lunarlight\OAuth\Failure;
use Lunarlight\OAuth\Reason;
use SensitiveParameter;
use Stringable;

/**
 * The tenant a sign-in is made under, checked to be one a path may hold.
 *
 * Every endpoint of the platform has the tenant in its path, and the tenant is what the caller is
 * given, often from a setting, so it is checked before it is written into one: a tenant of `..`
 * or with a `/` in it would send the credential to another path of the host than the token
 * endpoint.
 *
 * It is a tenant's id, a GUID in hexadecimal of either case; a domain of it, a host name of two
 * labels or more and without the root's dot; or one of the words `common`, `organizations` and
 * `consumers`, in lower case
 * (<https://learn.microsoft.com/en-us/entra/identity-platform/v2-protocols-oidc>, the `{tenant}`
 * values). Each of these is letters, digits, `-` and `.` alone, so it is written into a path as it
 * is and names one segment of it. It is kept as it was written.
 *
 * An app's own sign-in, the client credentials grant, is made under one tenant, by its id or one
 * of its domains, and never under one of the three words
 * (<https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-client-creds-grant-flow>,
 * the `tenant` parameter): {@see Tenant::isOne()} says which a tenant is.
 */
final readonly class Tenant implements Stringable
{
    /** The most bytes of a host name, and of one of its labels (RFC 1035, section 2.3.4). */
    private const int MOST_BYTES = 253;
    private const int MOST_LABEL_BYTES = 63;

    private function __construct(
        /** The tenant as it was written. */
        #[SensitiveParameter]
        public string $written,
        /** What it names. */
        public TenantKind $kind,
    ) {}

    /**
     * `text`, where it is a tenant.
     *
     * @throws Failure {@see Reason::Setting} where it is no tenant's id, no domain and none of the
     *                 three words
     */
    public static function of(#[SensitiveParameter] string $text): self
    {
        $kind = match (true) {
            $text === 'common' => TenantKind::Common,
            $text === 'organizations' => TenantKind::Organizations,
            $text === 'consumers' => TenantKind::Consumers,
            preg_match('/^[0-9a-fA-F]{8}(?:-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}$/D', $text) === 1 => TenantKind::Id,
            self::isDomain($text) => TenantKind::Domain,
            default => throw new Failure(Reason::Setting),
        };

        return new self($text, $kind);
    }

    /**
     * Whether it names one tenant, by its id or a domain, as an app's own sign-in with the client
     * credentials grant needs.
     */
    public function isOne(): bool
    {
        return $this->kind === TenantKind::Id || $this->kind === TenantKind::Domain;
    }

    public function __toString(): string
    {
        return $this->written;
    }

    /**
     * Whether `text` is a domain a tenant may have verified: a host name of two labels or more,
     * without the root's dot, which would make it another segment than the one Microsoft knows.
     * A label is letters, digits and hyphens, and neither begins nor ends with a hyphen, and the
     * last is no number, which a URL parser would read as an address.
     */
    private static function isDomain(#[SensitiveParameter] string $text): bool
    {
        $labels = explode('.', $text);
        $last = $labels[\count($labels) - 1];

        return \strlen($text) <= self::MOST_BYTES && \count($labels) > 1
            && Lists::all($labels, static fn(
                #[SensitiveParameter]
                string $label,
            ): bool => \strlen($label) <= self::MOST_LABEL_BYTES
                && preg_match('/^[A-Za-z0-9](?:[A-Za-z0-9-]*[A-Za-z0-9])?$/D', $label) === 1)
            && preg_match('/^(?:[0-9]+|0[xX][0-9a-fA-F]*)$/D', $last) !== 1;
    }
}
