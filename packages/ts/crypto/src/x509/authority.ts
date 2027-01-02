// A certificate issued by an authority the caller holds, rather than signed by its own key: what
// `SelfSigned` writes, but for the parts that say who signed it, as the Rust crate's
// `x509::Authority` issues it, byte for byte.

import type { Bytes } from '@nightworksio/lunarlight-shared';

import { OCTET_STRING, whole } from '../der.ts';
import type { Sign } from '../jws.ts';
import type { PrivateKey } from '../private.ts';
import type { PublicKey } from '../public.ts';
import type { Certificate } from '../x509.ts';
import type { NameConstraints } from './constraints.ts';
import {
    MadeError,
    type PublicOf,
    type SelfSigned,
    algorithmOf,
    certificateOf,
    generalNames,
    keyIdentifier,
    subjectOf,
    toBeSigned,
    under,
} from './made.ts';
import { alternativeNames, directory } from './names.ts';

/** The extension an authority's own key is identified by. */
const SUBJECT_KEY_IDENTIFIER = '2.5.29.14';

/**
 * An authority the caller holds, its certificate and its private key, which issues the certificates
 * of the keys below it.
 *
 * What it issues is what {@link SelfSigned} asks for, byte for byte as that writes it for the key
 * certified, but that the issuer is the authority's subject, as its certificate writes it; that it
 * is signed with the authority's key, under the algorithm that key signs with where the caller names
 * none; and that one extension follows the others, the authority key identifier RFC 5280's section
 * 4.2.1.1 has an authority write: the authority's own subject key identifier, as it is written, or
 * where it carries none that is an `OCTET STRING`, the one RFC 7093's first method derives from its
 * key.
 *
 * A name outside the authority's own {@link NameConstraints} is refused before anything is signed,
 * by the rules a check of the chain refuses it by. What the authorities above it constrain is not
 * known here, and neither is a date held to the authority's: a chain is checked for both.
 */
export class Authority {
    readonly #certificate: Certificate;
    readonly #key: PrivateKey;
    readonly #constraints: NameConstraints | undefined;

    private constructor(
        certificate: Certificate,
        key: PrivateKey,
        constraints: NameConstraints | undefined,
    ) {
        this.#certificate = certificate;
        this.#key = key;
        this.#constraints = constraints;
    }

    /**
     * The authority of the certificate `certificate`, which signs with `key`. It throws the
     * {@link MadeError} `not_an_authority` where the certificate is no authority's by its basic
     * constraints, may not sign certificates by its key usage, or has an empty subject, which RFC
     * 5280 has no certificate issued under; and `unreadable_constraints` where its name constraints
     * cannot be read.
     */
    static of(certificate: Certificate, key: PrivateKey): Authority {
        if (
            certificate.basicConstraints()?.authority() !== true ||
            !certificate.maySignCertificates() ||
            certificate.subject().isEmpty()
        ) {
            throw new MadeError('not_an_authority');
        }
        let constraints: NameConstraints | undefined;
        try {
            constraints = certificate.nameConstraints();
        } catch {
            throw new MadeError('unreadable_constraints');
        }
        return new Authority(certificate, key, constraints);
    }

    /**
     * The certificate `asked` asks for, for whoever holds the private half of `key`, issued by this
     * authority and signed by `sign`, its key's public half the one `publicOf` works out. It throws
     * the {@link MadeError} `algorithm` where the algorithm asked does not fit the authority's key
     * or is not one a certificate is signed under here, the `CryptoError` of `publicOf` or `sign`
     * where either refuses that key, the {@link MadeError} `unpaired` where it is not the one the
     * authority's certificate is for and `outside_constraints` where the authority may not vouch
     * for a name, and the `X509Error` `too_large` where the certificate would be larger than
     * one is read, or made out to more names than are read, asked in that order.
     */
    async issue(
        sign: Sign,
        publicOf: PublicOf,
        asked: SelfSigned,
        key: PublicKey,
    ): Promise<Certificate> {
        const signed = under(algorithmOf(asked), this.#key.kind());
        if (!(await publicOf(this.#key)).equals(this.#certificate.key())) {
            throw new MadeError('unpaired');
        }
        this.#vouches(asked);
        const tbs = toBeSigned(asked, signed.identifier, key, {
            name: this.#certificate.subject().der(),
            identifier: this.#identifier(),
        });
        return certificateOf(signed, sign, this.#key, tbs);
    }

    /**
     * That its constraints let it vouch for the subject and the names `asked` is made out to, read
     * as a chain's check reads them.
     */
    #vouches(asked: SelfSigned): void {
        const names = alternativeNames(generalNames(asked));
        if (this.#constraints === undefined) {
            return;
        }
        const subject = directory(subjectOf(asked));
        if (subject === undefined || this.#constraints.refusal(subject, names) !== undefined) {
            throw new MadeError('outside_constraints');
        }
    }

    /** The identifier of its key: the one its certificate carries, or one derived from the key. */
    #identifier(): Bytes {
        const held = this.#certificate.extension(SUBJECT_KEY_IDENTIFIER)?.value();
        return whole(held, OCTET_STRING) ?? keyIdentifier(this.#certificate.key().toSpki());
    }
}
