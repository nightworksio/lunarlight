// What this package answers for a vector of `vectors/webauthn/`, here and inside workerd, as the
// Rust crate's `tests/vectors.rs` describes it.

import { base64url, fromBase64url, x509 } from '@nightworksio/lunarlight-crypto';
import { fromBase64, hex } from '@nightworksio/lunarlight-encoding';
import { SecretText } from '@nightworksio/lunarlight-secret';

import { type Fields, drawing, fields, list, text } from '../../tools/vectors.ts';
import {
    AndroidAttest,
    AppAttest,
    AppKey,
    AuthenticationResponse,
    Ceremony,
    CredentialRecord,
    MetadataService,
    Models,
    RegistrationResponse,
    RelyingParty,
    unverifiedKeyDescription,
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
        case 'models':
            return Models.fromJson(text(fields(rest, ['models'])['models'])).toJson();
        case 'metadata':
            return metadata(
                fields(rest, [
                    'signer',
                    'roots',
                    'metadata',
                    'lists',
                    'held',
                    'now',
                    'anchor',
                    'overdue',
                ]),
            );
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
        case 'android-attest/description':
            return androidDescription(fields(rest, ['chain']));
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

/** What each DER of the list `value`, in base64 with padding, is read as. */
function ders<T>(value: unknown, read: (der: Uint8Array<ArrayBuffer>) => T): T[] {
    return list(value).map((written) => {
        const der = fromBase64(text(written));
        if (der === undefined) {
            throw new TypeError('a DER is not base64');
        }
        return read(der);
    });
}

async function metadata(input: Fields): Promise<unknown> {
    const roots = ders(input['roots'], (der) => x509.Certificate.read(der));
    const lists =
        input['lists'] === null
            ? 'unchecked'
            : ders(input['lists'], (der) => x509.RevocationList.read(der));
    const url = SecretText.of('https://mds.example/');
    const service = new MetadataService(url, text(input['signer']), roots, {
        anchor: input['anchor'] === 'name_and_key' ? 'name_and_key' : 'certificate',
        overdue: input['overdue'] === 'allowed' ? 'allowed' : 'refused',
    });
    const held = input['held'] === null ? undefined : Number(input['held']);
    const models = await service.check(text(input['metadata']), lists, held, moment(input));
    return models.toJson();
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

/** The certificates' DER the member `chain` of `input` writes in base64url. */
function chainOf(input: Fields): Uint8Array<ArrayBuffer>[] {
    return list(input['chain']).map((certificate) => {
        const written = fromBase64url(text(certificate));
        if (written === undefined) {
            throw new TypeError('a certificate is not base64url');
        }
        return written;
    });
}

function androidDescription(input: Fields): unknown {
    const chain = chainOf(input).map((der) => x509.Certificate.read(der));
    const described = unverifiedKeyDescription(chain);
    return {
        challenge: base64url(described.challenge),
        attestation_level: described.attestationLevel,
        key_level: described.keyLevel,
        hardware_origin: described.hardwareOrigin ?? null,
        software_origin: described.softwareOrigin ?? null,
        for_all_applications: described.forAllApplications,
        booted_verified: described.bootedVerified,
        packages: described.packages.map(({ name, version }) => ({
            name,
            version: String(version),
        })),
        signers: described.signers.map(base64url),
    };
}

async function androidAttestation(input: Fields): Promise<unknown> {
    const check = AndroidAttest.fromJson(text(input['configuration']));
    const attested = await check.attest(chainOf(input), bytes(input, 'challenge'), moment(input));
    return {
        key: base64url(attested.key.toSpki()),
        package: attested.package,
        version: String(attested.version),
        security_level: attested.securityLevel,
        factory_expired: attested.factoryExpired,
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
