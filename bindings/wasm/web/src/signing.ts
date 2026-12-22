// What webpush signs and seals through, and what makes a key of bytes a caller has:
// `crypto-rustcrypto`'s, on WebCrypto. `sign` and `sealPush` are what a `Sender` uses where it is
// handed none, named here for a caller that wraps them, and `verify` checks what `sign` made.
// `publicOf` is a private key's public half. `drawn` makes a private key of the bytes its source
// gives, with the point WebCrypto works out for a scalar on P-256, which `crypto`'s `VapidKey`
// needs beside it: an application that derives its VAPID scalar from a secret it keeps hands the
// scalar in as the source.

export {
    DrawError,
    type DrawReason,
    drawn,
    publicOf,
    sealPush,
    sign,
    verify,
} from '@nightworksio/lunarlight-crypto-rustcrypto';
