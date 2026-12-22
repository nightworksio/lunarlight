import { Secret, SecretText } from '../../secret/src/index.ts';
import type { Headers } from './retry.ts';
/** The credentials of one `Authorization` value. */
export declare class Authorization {
    #private;
    /** The most bytes of an `Authorization` value that are read. */
    static readonly MOST_BYTES: number;
    /** The most parameters read on one credential. */
    static readonly MOST_PARAMETERS = 16;
    private constructor();
    /**
     * One `Authorization` value read as RFC 9110 writes credentials; nothing where it is longer than
     * {@link Authorization.MOST_BYTES}, has more than {@link Authorization.MOST_PARAMETERS}
     * parameters or one named twice, or is not wholly in the grammar.
     */
    static parse(value: string): Authorization | undefined;
    /**
     * The credentials `headers` carry: those of the one `Authorization` field, and nothing where
     * there is none, where there are two, or where it is no credential.
     */
    static read(headers: Headers): Authorization | undefined;
    /** The scheme, as it was written. */
    scheme(): string;
    /** Whether the credentials are of `scheme`, whatever the case of either. */
    is(scheme: string): boolean;
    /** The token68 the credentials carry in place of parameters, where they carry one. */
    token68(): Secret | undefined;
    /** The value of the parameter `name`, whatever its case, where it was written. */
    parameter(name: string): Secret | undefined;
    /** Every parameter, in the order written, each name in lower case. */
    parameters(): readonly (readonly [string, Secret])[];
    /** The bearer token: the token68 of credentials of the `Bearer` scheme, in any case. */
    bearer(): Secret | undefined;
    /**
     * The value of an `Authorization` field of the `Basic` scheme (RFC 7617): `Basic `, then `user`,
     * `:` and `password` as UTF-8 in base64, padded. Nothing where `user` holds a `:`, which a service
     * reads as the end of the user, or where either holds one of ASCII's control characters, which
     * RFC 7617 refuses in both. The encoded pair holds the password, so it is a secret, shown by the
     * password's name where it has one.
     */
    static basicHeader(user: string, password: Secret): SecretText | undefined;
    /**
     * The user and the password of credentials of the `Basic` scheme, in any case: its token68 read
     * as base64, padded as it writes it, and parted at the first `:`; nothing where it is no such
     * pair in UTF-8.
     */
    basic(): readonly [Secret, Secret] | undefined;
}
