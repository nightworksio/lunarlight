// A chain of certificates checked to the caller's roots, as `x509.ts` says, and the signature of one
// certificate or one revocation list by the key of the authority above it, as the Rust crate's
// `x509::Check` checks them.

import { thrownAs } from '@nightworksio/lunarlight-shared';
import { CryptoError } from '../agreement.ts';
import { type Algorithm, curveOf } from '../algorithm.ts';
import { signatureFromDer } from '../ecdsa.ts';
import type { Verify } from '../jws.ts';
import type { PublicKey } from '../public.ts';
import { type Certificate, MOST_CHAIN } from '../x509.ts';
import { constrained } from './constraints.ts';
import { ChainError, type ChainReason } from './errors.ts';
import { type Sealed, signedAs } from './parts.ts';
import type { RevocationList } from './revocation.ts';

/**
 * The algorithms a chain is checked under unless the caller says otherwise: every one a certificate
 * is signed under, but RSA over SHA-1, whose collisions are made to order.
 */
export const ACCEPTED: readonly Algorithm[] = [
    'RsaPkcs1Sha256',
    'RsaPkcs1Sha384',
    'RsaPkcs1Sha512',
    'EcdsaP256Sha256',
    'EcdsaP256Sha384',
    'EcdsaP384Sha256',
    'EcdsaP384Sha384',
    'Ed25519',
    'MlDsa44',
    'MlDsa65',
    'MlDsa87',
];

/** How a chain is checked: to which roots, at what moment, under which algorithms, whether the key's own certificate and the root are held to their dates, and against which revocation lists. */
export class Check {
    readonly #roots: readonly Certificate[];
    readonly #now: Date;
    readonly #accepted: readonly Algorithm[];
    readonly #keysDates: boolean;
    readonly #rootsDates: boolean;
    readonly #lists: readonly RevocationList[] | undefined;
    readonly #ends: boolean;

    /**
     * A check to `roots` at `now`, under {@link ACCEPTED}, with every certificate held to its
     * dates, the root that ends the chain too: a root retired by letting it expire would otherwise
     * keep vouching for as long as a list of roots is not changed by hand.
     */
    constructor(
        roots: readonly Certificate[],
        now: Date,
        accepted: readonly Algorithm[] = ACCEPTED,
        keysDates = true,
        lists?: readonly RevocationList[],
        rootsDates = true,
        ends = true,
    ) {
        this.#roots = roots;
        this.#now = now;
        this.#accepted = accepted;
        this.#keysDates = keysDates;
        this.#rootsDates = rootsDates;
        this.#lists = lists;
        this.#ends = ends;
    }

    /** The same check under the algorithms `accepted` alone: RSA over SHA-1 among them, for a chain an old authenticator carries. */
    accepting(accepted: readonly Algorithm[]): Check {
        return new Check(
            this.#roots,
            this.#now,
            accepted,
            this.#keysDates,
            this.#lists,
            this.#rootsDates,
            this.#ends,
        );
    }

    /** The same check, with the dates of the key's own certificate set aside, which the device that made the key wrote. */
    ignoringTheKeysDates(): Check {
        return new Check(
            this.#roots,
            this.#now,
            this.#accepted,
            false,
            this.#lists,
            this.#rootsDates,
            this.#ends,
        );
    }

    /**
     * The same check, with the dates of the roots set aside: for a caller that holds each root to
     * dates of its own, as one that keeps when an authority was trusted does.
     */
    ignoringTheRootsDates(): Check {
        return new Check(
            this.#roots,
            this.#now,
            this.#accepted,
            this.#keysDates,
            this.#lists,
            false,
            this.#ends,
        );
    }

    /**
     * The same check, with the end of each certificate of the chain set aside, and the start of
     * none: one that is past its dates vouches still, and one that is before them does not. The
     * roots are held to theirs all the same. An end is how a key that nobody takes back stops
     * vouching, so this is for an issuer that says its certificates hold past theirs, as Google
     * says of the keys put into Android phones in the factory, and such a chain wants a list of
     * what was taken back beside it.
     */
    ignoringExpiry(): Check {
        return new Check(
            this.#roots,
            this.#now,
            this.#accepted,
            this.#keysDates,
            this.#lists,
            this.#rootsDates,
            false,
        );
    }

    /**
     * The same check, with each certificate of the chain held to its issuer's revocation list among
     * `lists` (RFC 5280, section 6.3): one the issuer signed, that answers at the moment of checking
     * and marks critical nothing that is not read here. A certificate a list of its issuer's names
     * is `revoked`, and one no list answers for is `revocation_unknown`, so a list that could not be
     * fetched is never taken for one that names nothing. The root is asked about nowhere: it is
     * trusted because the caller chose it.
     */
    against(lists: readonly RevocationList[]): Check {
        return new Check(
            this.#roots,
            this.#now,
            this.#accepted,
            this.#keysDates,
            lists,
            this.#rootsDates,
            this.#ends,
        );
    }

    /**
     * That `chain`, the key's own certificate first, vouches for its key, as `verify` checks its
     * signatures. It throws the {@link ChainError} of the first rule of the module it breaks.
     */
    async verify(verify: Verify, chain: readonly Certificate[]): Promise<void> {
        const last = chain.at(-1);
        if (last === undefined) {
            throw new ChainError('empty');
        }
        if (chain.length > MOST_CHAIN) {
            throw new ChainError('too_long');
        }
        if (!chain.every((certificate) => certificate.understood())) {
            throw new ChainError('critical_extension');
        }
        const dated = chain.filter((_, at) => this.#keysDates || at > 0);
        if (!dated.every((certificate) => this.#within(certificate))) {
            throw new ChainError('out_of_date');
        }
        await this.#linked(verify, chain);
        await this.#rooted(verify, last, chain);
    }

    /**
     * Whether `certificate` holds at the moment of checking: from its first second, and to its last
     * where the ends are held to.
     */
    #within(certificate: Certificate): boolean {
        const begun = certificate.notBefore() * 1000 <= this.#now.getTime();
        return begun && (!this.#ends || certificate.holdsAt(this.#now));
    }

    /**
     * That each certificate of `chain` after the first is an authority that signed the one before
     * it, checked from the key's own up, one at a time, so the error is the first link's that
     * breaks a rule.
     */
    async #linked(verify: Verify, chain: readonly Certificate[]): Promise<void> {
        for (const [at, upper] of chain.entries()) {
            const lower = chain[at - 1];
            if (lower === undefined) {
                continue;
            }
            if (!lower.issuer().is(upper.subject())) {
                throw new ChainError('unlinked');
            }
            const constraints = upper.basicConstraints();
            if (constraints?.authority() !== true || !upper.maySignCertificates()) {
                throw new ChainError('not_an_authority');
            }
            // `at - 1` authorities stand between this one and the key's own certificate.
            if (at - 1 > (constraints.longestPath() ?? Infinity)) {
                throw new ChainError('path_too_long');
            }
            await signedBy(lower.sealed(), upper.key(), verify, this.#accepted);
        }
    }

    /**
     * That a root of the check signed `last`, the last certificate of `chain`, and that every
     * certificate of the chain bears only names it and the authorities below it may vouch for: a
     * {@link ChainError} of `no_root` where none signed it, of `unsupported_algorithm` where `verify`
     * does not check the one it is signed under, and where each that signed it refuses it, of
     * `root_out_of_date`, of `path_too_long` where it allows a shorter path, or of the names.
     */
    async #rooted(verify: Verify, last: Certificate, chain: readonly Certificate[]): Promise<void> {
        let refused = new ChainError('no_root');
        for (const root of this.#roots) {
            const itself =
                chain.length === 1 &&
                last.subject().is(root.subject()) &&
                last.key().equals(root.key());
            // A root of the issuer's name that did not sign it is no root of it.
            if (!last.issuer().is(root.subject()) || itself) {
                continue;
            }
            try {
                await signedBy(last.sealed(), root.key(), verify, this.#accepted);
            } catch (error) {
                // Another root of the name may have signed it. Nobody knows whether this one did
                // where its algorithm is not checked, which is no chain to another root.
                const unsigned = thrownAs(error, ChainError);
                if (unsigned.kind === 'unsupported_algorithm' && refused.kind === 'no_root') {
                    refused = unsigned;
                }
                continue;
            }
            const unheld = await this.#unheldBy(verify, root, chain);
            if (unheld === undefined) {
                return;
            }
            refused = new ChainError(unheld);
        }
        throw refused;
    }

    /**
     * Why `root`, which signed the last of `chain`, does not hold it, or nothing where it does.
     * Another issue of the root may still: one in date, one that allows a longer path, or one that
     * constrains nothing.
     */
    async #unheldBy(
        verify: Verify,
        root: Certificate,
        chain: readonly Certificate[],
    ): Promise<ChainReason | undefined> {
        if (this.#rootsDates && !root.holdsAt(this.#now)) {
            return 'root_out_of_date';
        }
        if (!withinPath(chain, root)) {
            return 'path_too_long';
        }
        return constrained(chain, root) ?? (await this.#revoked(verify, chain, root));
    }

    /**
     * Why a certificate of `chain`, which `root` anchors, is not one its issuer still vouches for:
     * `revoked` where a list of its issuer's names it, and `revocation_unknown` where none answers
     * for it. Nothing, where each is answered for or the check is given no lists.
     */
    async #revoked(
        verify: Verify,
        chain: readonly Certificate[],
        root: Certificate,
    ): Promise<'revoked' | 'revocation_unknown' | undefined> {
        const lists = this.#lists;
        if (lists === undefined) {
            return undefined;
        }
        for (const [at, held] of chain.entries()) {
            // An issue of the root itself is the root, which no list answers for.
            if (held.subject().is(root.subject()) && held.key().equals(root.key())) {
                continue;
            }
            const refused = await this.#listed(verify, held, chain[at + 1] ?? root, lists);
            if (refused !== undefined) {
                return refused;
            }
        }
        return undefined;
    }

    /**
     * Why `held`, which `issuer` signed, is not vouched for by `lists`: `revoked` by the first of
     * them that names it, and `revocation_unknown` where none is the issuer's. Nothing, where it is.
     */
    async #listed(
        verify: Verify,
        held: Certificate,
        issuer: Certificate,
        lists: readonly RevocationList[],
    ): Promise<'revoked' | 'revocation_unknown' | undefined> {
        let answered = false;
        for (const list of lists) {
            if (!list.answersFor(issuer, this.#now)) {
                continue;
            }
            try {
                await signedBy(list.sealed(), issuer.key(), verify, this.#accepted);
            } catch {
                // Another list of the name may be the issuer's.
                continue;
            }
            if (list.names(held)) {
                return 'revoked';
            }
            answered = true;
        }
        return answered ? undefined : 'revocation_unknown';
    }
}

/**
 * Whether no more authorities stand between `root` and the key's own certificate, the first of
 * `chain`, than the root allows, where it limits them. One issued under its own name, as an issue
 * of the root itself is, does not count (RFC 5280, section 6.1.4).
 */
function withinPath(chain: readonly Certificate[], root: Certificate): boolean {
    const between = chain.slice(1).filter((held) => !held.issuer().is(held.subject()));
    return between.length <= (root.basicConstraints()?.longestPath() ?? Infinity);
}

/**
 * That `key` signed `sealed`, as `verify` checks it, under an algorithm among `accepted`: a
 * {@link ChainError} of `unaccepted_algorithm` where it is signed under another, of
 * `unsupported_algorithm` where `verify` does not check the one it is, and of `unsigned` where the
 * signature is not the key's or `verify` refuses the key.
 */
async function signedBy(
    sealed: Sealed,
    key: PublicKey,
    verify: Verify,
    accepted: readonly Algorithm[],
): Promise<void> {
    const algorithm = signedAs(sealed, key);
    if (algorithm === undefined || !accepted.includes(algorithm)) {
        throw new ChainError('unaccepted_algorithm');
    }
    const { bytes, signature } = sealed;
    // X.509 writes an ECDSA signature as DER, and the ports take `r` and `s` at the length of the
    // curve.
    const curve = curveOf(key.kind());
    const fixed = curve === undefined ? signature : signatureFromDer(curve, signature);
    let holds = false;
    try {
        holds =
            fixed !== undefined &&
            (await verify(algorithm, key, new Uint8Array(bytes), new Uint8Array(fixed)));
    } catch (error) {
        if (error instanceof CryptoError && error.kind === 'unsupported') {
            throw new ChainError('unsupported_algorithm');
        }
        // A key the implementation refuses signed nothing.
    }
    if (!holds) {
        throw new ChainError('unsigned');
    }
}
