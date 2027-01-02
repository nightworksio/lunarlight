// The limits a caller is given where it sets none are the Rust crate's, as the crate's own test
// writes them into its tables, so the two cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    Limits,
    ML_DSA_44_LENGTH,
    ML_DSA_65_LENGTH,
    ML_DSA_87_LENGTH,
    SEALING_KEY_LENGTH,
    SEALING_KEY_PURPOSE,
    SEALING_KEY_VERSION,
    der,
    password,
    x509,
} from '../src/index.ts';

test('the default limits are the Rust crate’s', () => {
    const limits = new Limits();
    expect(tables('crypto')['JWK_LIMITS']).toEqual({
        bytes: limits.mostBytes(),
        keys: limits.mostKeys(),
    });
});

test('an ML-DSA key is as long, and a tag number as large, as the Rust crate reads them', () => {
    expect(tables('crypto')['ML_DSA_LENGTHS']).toEqual({
        ml_dsa_44: ML_DSA_44_LENGTH,
        ml_dsa_65: ML_DSA_65_LENGTH,
        ml_dsa_87: ML_DSA_87_LENGTH,
    });
    expect(tables('crypto')['MOST_TAG_NUMBER']).toBe(der.MOST_TAG_NUMBER);
});

test('a value is sealed under a key of its own length in the form the Rust crate seals in', () => {
    expect(tables('crypto')['SEALING_KEY']).toEqual({
        length: SEALING_KEY_LENGTH,
        purpose: SEALING_KEY_PURPOSE,
        version: SEALING_KEY_VERSION,
    });
});

test('a password’s hash is made and read within the bounds the Rust crate holds it to', () => {
    const { ARGON2ID, BCRYPT, QT_PBKDF2_SHA512 } = password;
    const limits = new password.Limits();
    expect(QT_PBKDF2_SHA512.iterations).toBe(password.QT_ITERATIONS);
    expect(tables('crypto')['PASSWORD']).toEqual({
        argon2id: { lanes: ARGON2ID.lanes, memory: ARGON2ID.memory, passes: ARGON2ID.passes },
        bcrypt_cost: BCRYPT.cost,
        fewest_hash_bytes: password.FEWEST_HASH_BYTES,
        fewest_password_chars: password.FEWEST_PASSWORD_CHARS,
        fewest_salt_bytes: password.FEWEST_SALT_BYTES,
        floor: {
            argon2id_work: password.FLOOR_ARGON2_WORK,
            bcrypt_cost: password.FLOOR_BCRYPT_COST,
            qt_iterations: password.FLOOR_QT_ITERATIONS,
        },
        limits: {
            cost: limits.mostCost(),
            lanes: limits.mostLanes(),
            memory: limits.mostMemory(),
            passes: limits.mostPasses(),
        },
        most_bcrypt_bytes: password.MOST_BCRYPT_BYTES,
        most_hash_bytes: password.MOST_HASH_BYTES,
        most_password_bytes: password.MOST_PASSWORD_BYTES,
        most_salt_bytes: password.MOST_SALT_BYTES,
        most_written_bytes: password.MOST_WRITTEN_BYTES,
        qt_iterations: password.QT_ITERATIONS,
        salt_length: password.SALT_LENGTH,
    });
});

test('as many names are read of a certificate as the Rust crate reads', () => {
    expect(tables('crypto')['X509_MOST_NAMES']).toBe(x509.MOST_NAMES);
});

test('as many bytes are read of a revocation list as the Rust crate reads', () => {
    expect(tables('crypto')['X509_MOST_LIST_BYTES']).toBe(x509.MOST_LIST_BYTES);
});

test('a certificate is made within the dates and the common name the Rust crate makes it with', () => {
    expect(tables('crypto')['X509_MADE']).toEqual({
        first_second: x509.FIRST_SECOND,
        last_second: x509.LAST_SECOND,
        most_common_name: x509.MOST_COMMON_NAME,
    });
});
