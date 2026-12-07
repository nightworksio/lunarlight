<?php

declare(strict_types=1);

namespace Lunarlight\OAuth\Vendors\Microsoft;

/** What a {@see Tenant} names, by the name it has in every language. */
enum TenantKind: string
{
    /** One tenant, by its id: a GUID. */
    case Id = 'id';

    /** One tenant, by a domain verified for it, such as `contoso.onmicrosoft.com`. */
    case Domain = 'domain';

    /** Any work or school account, or any personal Microsoft account. */
    case Common = 'common';

    /** Any work or school account. */
    case Organizations = 'organizations';

    /** Any personal Microsoft account. */
    case Consumers = 'consumers';
}
