// What this package answers for a vector of `vectors/webauthn/`, here and inside workerd, as the
// Rust crate's `tests/vectors.rs` describes it.

import { hex } from '@nightworksio/lunarlight-encoding';
import { base64url, fromBase64url } from '@nightworksio/lunarlight-crypto';

import { type Fields, drawing, fields, list, text } from '../../tools/vectors.ts';
import {
    AndroidAttest,
    AppAttest,
    AppKey,
    AuthenticationResponse,
    Ceremony,
    CredentialRecord,
    RegistrationResponse,
    RelyingParty,
} from '../src/index.ts';

/** What this package answers for `input`, by its kind. */
export async function answer(input: Fields): Promise<unknown> {
    const { kind, ...rest } = input;
    switch (kind) {
        case 'configuration':
            RelyingParty.fromJson(text(fields(rest, ['configuration'])['configuration']));
            return true;
        case 'registration-options':
            return registrationOptions(
                fields(rest, ['configuration', 'drawn', 'now', 'user', 'excluded']),
            );
        case 'authentication-options':
            return authenticationOptions(
                fields(rest, ['configuration', 'drawn', 'now', 'allowed']),
            );
        case 'registration':
            return registration(fields(rest, ['configuration', 'ceremony', 'response', 'now']));
        case 'authentication':
            return authentication(
                fields(rest, ['configuration', 'ceremony', 'response', 'record', 'now']),
            );
        case 'record':
            return CredentialRecord.fromJson(text(fields(rest, ['record'])['record'])).toJson();
        case 'ceremony':
            return Ceremony.fromJson(text(fields(rest, ['ceremony'])['ceremony'])).toJson();
        case 'app-attest/configuration':
            AppAttest.fromJson(text(fields(rest, ['configuration'])['configuration']));
            return true;
        case 'app-attest/attestation':
            return attestation(
                fields(rest, ['configuration', 'key_id', 'attestation', 'client_data_hash', 'now']),
            );
        case 'app-attest/assertion':
            return assertion(
                fields(rest, ['configuration', 'key', 'assertion', 'client_data_hash']),
            );
        case 'app-attest/key':
            return AppKey.fromJson(text(fields(rest, ['key'])['key'])).toJson();
        case 'android-attest/configuration':
            AndroidAttest.fromJson(text(fields(rest, ['configuration'])['configuration']));
            return true;
        case 'android-attest/attestation':
            return androidAttestation(fields(rest, ['configuration', 'chain', 'challenge', 'now']));
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

/** The moment `now` holds, in seconds. */
function moment(input: Fields): Date {
    return new Date(Number(input['now']) * 1000);
}

/** The bytes the member `name` of `input` writes in base64url. */
function bytes(input: Fields, name: string): Uint8Array<ArrayBuffer> {
    const written = fromBase64url(text(input[name]));
    if (written === undefined) {
        throw new TypeError(`${name} is not base64url`);
    }
    return written;
}

async function attestation(input: Fields): Promise<unknown> {
    const check = AppAttest.fromJson(text(input['configuration']));
    const attested = await check.attest(
        input['key_id'] === null ? undefined : bytes(input, 'key_id'),
        bytes(input, 'attestation'),
        bytes(input, 'client_data_hash'),
        moment(input),
    );
    return {
        key: attested.key.toJson(),
        receipt: base64url(attested.receipt),
        validation_category: attested.validationCategory ?? null,
        bundle_version: attested.bundleVersion ?? null,
    };
}

async function androidAttestation(input: Fields): Promise<unknown> {
    const check = AndroidAttest.fromJson(text(input['configuration']));
    const chain = list(input['chain']).map((certificate) => {
        const written = fromBase64url(text(certificate));
        if (written === undefined) {
            throw new TypeError('a certificate is not base64url');
        }
        return written;
    });
    const attested = await check.attest(chain, bytes(input, 'challenge'), moment(input));
    return {
        key: base64url(attested.key.toSpki()),
        package: attested.package,
        version: String(attested.version),
        security_level: attested.securityLevel,
    };
}

async function assertion(input: Fields): Promise<unknown> {
    const check = AppAttest.fromJson(text(input['configuration']));
    const key = AppKey.fromJson(text(input['key']));
    const asserted = await check.assert(
        key,
        bytes(input, 'assertion'),
        bytes(input, 'client_data_hash'),
    );
    return {
        key: asserted.key.toJson(),
        validation_category: asserted.validationCategory ?? null,
        bundle_version: asserted.bundleVersion ?? null,
    };
}

/** The records a list of JSON texts writes. */
function records(value: unknown): CredentialRecord[] {
    return list(value).map((record) => CredentialRecord.fromJson(text(record)));
}

function registrationOptions(input: Fields): unknown {
    const party = RelyingParty.fromJson(text(input['configuration']));
    const user = fields(input['user'], ['id', 'name', 'display_name']);
    const begun = party.beginRegistration(
        moment(input),
        {
            id: fromBase64url(text(user['id'])) ?? new Uint8Array(),
            name: text(user['name']),
            displayName: text(user['display_name']),
        },
        records(input['excluded']),
        drawing(text(input['drawn'])),
    );
    return { options: JSON.parse(begun.options()) as unknown, ceremony: begun.ceremony().toJson() };
}

function authenticationOptions(input: Fields): unknown {
    const party = RelyingParty.fromJson(text(input['configuration']));
    const begun = party.beginAuthentication(
        moment(input),
        records(input['allowed']),
        drawing(text(input['drawn'])),
    );
    return { options: JSON.parse(begun.options()) as unknown, ceremony: begun.ceremony().toJson() };
}

async function registration(input: Fields): Promise<unknown> {
    const party = RelyingParty.fromJson(text(input['configuration']));
    const ceremony = Ceremony.fromJson(text(input['ceremony']));
    const response = RegistrationResponse.fromJson(text(input['response']));
    const registered = await party.register(ceremony, response, moment(input));
    return {
        record: registered.record.toJson(),
        user_verified: registered.userVerified,
        extensions: registered.extensions === undefined ? null : hex(registered.extensions),
    };
}

async function authentication(input: Fields): Promise<unknown> {
    const party = RelyingParty.fromJson(text(input['configuration']));
    const ceremony = Ceremony.fromJson(text(input['ceremony']));
    const response = AuthenticationResponse.fromJson(text(input['response']));
    const record = CredentialRecord.fromJson(text(input['record']));
    const signedIn = await party.authenticate(ceremony, response, record, moment(input));
    return {
        record: signedIn.record.toJson(),
        user_verified: signedIn.userVerified,
        counter_regressed: signedIn.counterRegressed,
        extensions: signedIn.extensions === undefined ? null : hex(signedIn.extensions),
    };
}
