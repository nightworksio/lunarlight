// The port a secret is read through.

import type { Secret } from './secret.ts';

/**
 * Where secrets are read: the environment on a runner, a platform's secrets on a serverless
 * platform, as the Rust crate's `Secrets` port is.
 *
 * A component that needs a credential takes a `Secrets` and asks it by name; it never reads the
 * environment itself, which is what lets it run where there is none. The package holds the
 * interface alone, since each host reads its secrets in a way of its own and writes the one over
 * what it has.
 */
export interface Secrets {
    /**
     * The secret named `name`. The promise is rejected where no secret has the name, where it is
     * given more than one way, or where its store did not answer, and the rejection names the
     * secret and never a value.
     */
    get(name: string): Promise<Secret>;
}
