// The `Sign` and `Verify` ports `crypto`'s `sign` and `verify` take, and the public half of a
// private key: `crypto-rustcrypto`'s, which `token` signs with already. With them `crypto`'s JWS,
// JWT and JWK make and check a signed JWT, such as an OpenID Connect id token under RS256, and
// publish the key it is checked with.

export {
    publicOf,
    sign,
    verify,
} from "@nightworksio/lunarlight-crypto-rustcrypto";
