//! Android's key attestation outside Web Authentication: a key an app made
//! in an Android phone's keystore, which a chain of certificates rooted in
//! Google's vouches is kept where it says and was made for the app it
//! names, checked as App Attest checks an Apple app's key.
//!
//! The chain is the one `KeyStore.getCertificateChain()` answers, the
//! key's own certificate first. Its first certificate carries the key's
//! description (extension `1.3.6.1.4.1.11129.2.1.17`), read as
//! `android-key` reads it, whose schema Android gives in "Key and ID
//! attestation"
//! (<https://source.android.com/docs/security/features/keystore/attestation>).
//! It is checked as "Verify hardware-backed key pairs with key attestation"
//! (<https://developer.android.com/privacy-and-security/security-key-attestation>)
//! asks, in this order:
//!
//! 1. the description is read, and is the only one in the chain, as one
//!    nearer to the root would be of a key that may have written this one;
//!    it names the challenge the server drew, lets no other app use the
//!    key, and says the keystore made the key rather than took it in from
//!    outside;
//! 2. the key is kept, and its attestation made, at the security level
//!    the check takes or above, the trusted environment by default, and
//!    the secure hardware itself says it made the key;
//! 3. the secure hardware's root of trust, `rootOfTrust`, says the phone's
//!    bootloader is locked and its verified boot state is `Verified`;
//! 4. the app the description names, `attestationApplicationId`, is one
//!    the check takes: a package it lists, signed by no certificate but
//!    those it lists for that package;
//! 5. no certificate of the chain is one Google's status list names,
//!    where the caller hands one over, which it fetches from
//!    <https://android.googleapis.com/attestation/status>;
//! 6. and the chain reaches one of the roots at the moment given, Google's
//!    by default, the dates of the key's own certificate set aside, as the
//!    phone wrote them, and the end of a factory's certificates where
//!    Google says so.
//!
//! # Factory keys past their end
//!
//! A phone launched before 2021 holds a key put into it in the factory,
//! whose certificates end and cannot be replaced. Google has verifiers go on
//! trusting a chain to the root of the subject
//! `SERIALNUMBER=f92009e853b6b045` whatever its certificates' ends say,
//! "unless they appear in the certificate revocation list", and go on
//! holding the certificates of Remote Key Provisioning to theirs ("Expired
//! factory keys", on the page above). So it is done here by default, and no
//! wider than that:
//!
//! - the chain reaches a root of that subject, and no other;
//! - the certificate under that root names a serial number in its subject,
//!   as the factory's do and Remote Key Provisioning's do not, which is how
//!   Google's own library tells the two apart
//!   (<https://github.com/android/keyattestation>), and none of the chain
//!   carries the extension only a provisioned key's has;
//! - the check was given the status list: without it nobody knows whether
//!   the key was taken back, and the chain is refused as it is out of date;
//! - an end alone is set aside. A certificate that is not valid yet, a
//!   signature, a name and a path are held to as ever, and so is the root.
//!
//! What was attested so says it ([`AndroidAttested::factory_expired`]), for
//! a caller that holds to the dates.
//!
//! The root's own certificate as such a phone sends it ended in May 2026.
//! It is the root itself, by its name and its key, so a chain that ends in
//! it is checked without it.
//!
//! The app is the operating system's word: Android's keystore service, not
//! the secure hardware, writes it into the list the operating system
//! enforces. The hardware signs it as it is handed over, so on a phone
//! whose bootloader is unlocked, or whose operating system is not the one
//! its maker signed, it can name any app. The root of trust is the
//! hardware's own word on that, which is why step 3 comes before the app
//! is believed. A check that takes keys kept in software takes the
//! operating system's word on everything, and does not ask the root of
//! trust; one told to trust an unlocked or unverified phone does not
//! either, and then an app's key proves less than the app it names.
//!
//! The challenge is the caller's to draw, and to answer once. What a
//! description says of the phone's patch levels is not read.

use jiff::Timestamp;
use lunarlight_crypto::der::{self, Reader, Tag};
use lunarlight_crypto::x509::{Certificate, ChainError, MOST_CHAIN};
use lunarlight_crypto::{PublicKey, Verifier};
use lunarlight_encoding::decode_base64url;
use serde_json::{Map, Value};

use crate::attestation::{Description, Trust, X5c, certificates, described, rooted};
use crate::error::{Error, Kind};
use crate::party::{Keystore, MOST_CONFIGURATION_BYTES, Unrooted, listed_once, root, texts};
use crate::record::Attestation;
use crate::status::StatusList;

/// Google's roots of Android's key attestation, as Google publishes them at
/// <https://android.googleapis.com/attestation/root>, read there on 1
/// January 2027. Each is DER in base64 with padding, as a configuration
/// writes a root; in their order, and by the SHA-256 of that DER:
///
/// - the RSA root of the subject `SERIALNUMBER=f92009e853b6b045`, which
///   holds until 15 March 2042,
///   `cedb1cb6dc896ae5ec797348bce9286753c2b38ee71ce0fbe34a9a1248800dfc`;
/// - the ECDSA root on P-384, Key Attestation CA1, which holds until 15
///   July 2035,
///   `6d9db4ce6c5c0b293166d08986e05774a8776ceb525d9e4329520de12ba4bcc0`;
/// - the ML-DSA-87 root, PQC Key Attestation CA1, which holds from 30
///   October 2026 until 30 October 2036 and signs the chains of
///   post-quantum keys alone,
///   `186b2e7eeb8d5b6a644fb6cf26d03ffed25c803da1fb7791d798dac390c4ae28`.
///
/// A chain may end in an earlier certificate of the RSA root, of the same
/// name and key, which reaches this one. A chain to the third is checked
/// where the [`Verifier`] carries ML-DSA-87, as every implementation the kit
/// ships does, `lunarlight-crypto-rustcrypto` by its `ml-dsa` feature; one
/// that does not refuses it as
/// [`ChainError::UnsupportedAlgorithm`], and says nothing of the chain.
pub const ANDROID_ATTESTATION_ROOTS: [&str; 3] = [
    "MIIFHDCCAwSgAwIBAgIJAPHBcqaZ6vUdMA0GCSqGSIb3DQEBCwUAMBsxGTAXBgNVBAUTEGY5MjAwOWU4NTNiNmIwNDUwHhcNMjIwMzIwMTgwNzQ4WhcNNDIwMzE1MTgwNzQ4WjAbMRkwFwYDVQQFExBmOTIwMDllODUzYjZiMDQ1MIICIjANBgkqhkiG9w0BAQEFAAOCAg8AMIICCgKCAgEAr7bHgiuxpwHsK7Qui8xUFmOr75gvMsd/dTEDDJdSSxtf6An7xyqpRR90PL2abxM1dEqlXnf2tqw1Ne4Xwl5jlRfdnJLmN0pTy/4lj4/7tv0Sk3iiKkypnEUtR6WfMgH0QZfKHM1+di+y9TFRtv6y//0rb+T+W8a9nsNL/ggjnar86461qO0rOs2cXjp3kOG1FEJ5MVmFmBGtnrKpa73XpXyTqRxB/M0n1n/W9nGqC4FSYa04T6N5RIZGBN2z2MT5IKGbFlbC8UrW0DxW7AYImQQcHtGl/m00QLVWutHQoVJYnFPlXTcHYvASLu+RhhsbDmxMgJJ0mcDpvsC4PjvB+TxywElgS70vE0XmLD+OJtvsBslHZvPBKCOdT0MS+tgSOIfga+z1Z1g7+DVagf7quvmag8jfPioyKvxnK/EgsTUVi2ghzq8wm27ud/mIM7AY2qEORR8Go3TVB4HzWQgpZrt3i5MIlCaY504LzSRiigHCzAPlHws+W0rB5N+er5/2pJKnfBSDiCiFAVtCLOZ7gLiMm0jhO2B6tUXHI/+MRPjy02i59lINMRRev56GKtcd9qO/0kUJWdZTdA2XoS82ixPvZtXQpUpuL12ab+9EaDK8Z4RHJYYfCT3Q5vNAXaiWQ+8PTWm2QgBR/bkwSWc+NpUFgNPN9PvQi8WEg5UmAGMCAwEAAaNjMGEwHQYDVR0OBBYEFDZh4QB8iAUJUYtEbEf/GkzJ6k8SMB8GA1UdIwQYMBaAFDZh4QB8iAUJUYtEbEf/GkzJ6k8SMA8GA1UdEwEB/wQFMAMBAf8wDgYDVR0PAQH/BAQDAgIEMA0GCSqGSIb3DQEBCwUAA4ICAQB8cMqTllHc8U+qCrOlg3H7174lmaCsbo/bJ0C17JEgMLb4kvrqsXZs01U3mB/qABg/1t5Pd5AORHARs1hhqGICW/nKMav574f9rZN4PC2ZlufGXb7sIdJpGiO9ctRhiLuYuly10JccUZGEHpHSYM2GtkgYbZba6lsCPYAAP83cyDV+1aOkTf1RCp/lM0PKvmxYN10RYsK631jrleGdcdkxoSK//mSQbgcWnmAEZrzHoF1/0gso1HZgIn0YLzVhLSA/iXCX4QT2h3J5z3znluKG1nv8NQdxei2DIIhASWfu804CA96cQKTTlaae2fweqXjdN1/v2nqOhngNyz1361mFmr4XmaKH/ItTwOe72NI9ZcwS1lVaCvsIkTDCEXdm9rCNPAY10iTunIHFXRh+7KPzlHGewCq/8TOohBRn0/NNfh7uRslOSZ/xKbN9tMBtw37Z8d2vvnXq/YWdsm1+JLVwn6yYD/yacNJBlwpddla8eaVMjsF6nBnIgQOf9zKSe06nSTqvgwUHosgOECZJZ1EuzbH4yswbt02tKtKEFhx+v+OTge/06V+jGsqTWLsfrOCNLuA8H++z+pUENmpqnnHovaI47gC+TNpkgYGkkBT6B/m/U01BuOBBTzhIlMEZq9qkDWuM2cA5kW5V3FJUcfHnw1IdYIg2Wxg7yHcQZemFQg==",
    "MIICIjCCAaigAwIBAgIRAISp0Cl7DrWK5/8OgN52BgUwCgYIKoZIzj0EAwMwUjEcMBoGA1UEAwwTS2V5IEF0dGVzdGF0aW9uIENBMTEQMA4GA1UECwwHQW5kcm9pZDETMBEGA1UECgwKR29vZ2xlIExMQzELMAkGA1UEBhMCVVMwHhcNMjUwNzE3MjIzMjE4WhcNMzUwNzE1MjIzMjE4WjBSMRwwGgYDVQQDDBNLZXkgQXR0ZXN0YXRpb24gQ0ExMRAwDgYDVQQLDAdBbmRyb2lkMRMwEQYDVQQKDApHb29nbGUgTExDMQswCQYDVQQGEwJVUzB2MBAGByqGSM49AgEGBSuBBAAiA2IABCPaI3FO3z5bBQo8cuiEas4HjqCtG/mLFfRT0MsIssPBEEU5Cfbt6sH5yOAxqEi5QagpU1yX4HwnGb7OtBYpDTB57uH5Eczm34A5FNijV3s0/f0UPl7zbJcTx6xwqMIRq6NCMEAwDwYDVR0TAQH/BAUwAwEB/zAOBgNVHQ8BAf8EBAMCAQYwHQYDVR0OBBYEFFIyuyz7RkOb3NaBqQ5lZuA0QepAMAoGCCqGSM49BAMDA2gAMGUCMETfjPO/HwqReR2CS7p0ZWoD/LHs6hDi422opifHEUaYLxwGlT9SLdjkVpz0UUOR5wIxAIoGyxGKRHVTpqpGRFiJtQEOOTp/+s1GcxeYuR2zh/80lQyu9vAFCj6E4AXc+osmRg==",
    "MIIdmzCCC3KgAwIBAgIUa1PvuLzDHNz+BSeOeeECKB85SHswCwYJYIZIAWUDBAMTMFYxCzAJBgNVBAYTAlVTMRMwEQYDVQQKDApHb29nbGUgTExDMRAwDgYDVQQLDAdBbmRyb2lkMSAwHgYDVQQDDBdQUUMgS2V5IEF0dGVzdGF0aW9uIENBMTAeFw0yNjEwMzAxOTI1MjJaFw0zNjEwMzAxOTI1MjJaMFYxCzAJBgNVBAYTAlVTMRMwEQYDVQQKDApHb29nbGUgTExDMRAwDgYDVQQLDAdBbmRyb2lkMSAwHgYDVQQDDBdQUUMgS2V5IEF0dGVzdGF0aW9uIENBMTCCCjIwCwYJYIZIAWUDBAMTA4IKIQCdYO7IQCGdrGM1ks6O1JUAgo+m4+/Ab0AWZTf6dAcv6WMt62ZcLscp+pVSl8usqvUZoZ58weWHmoQb8+n71/7bL8olJFaRnBIV+KPLN7l8eOPIp46hrylhyTLUX4OITBlylM3Fdb1GfIHmZojvUMIqCW2I5eeYWtUXCcc6hzuzJvPs5ukHPG4Nkk0KeeAcoKwRZyp2Q1756Du0l82tWhXHrnlUBnY/l5oRi97YKpymYJqAvOqTYszFULhoKq7WQaxJZWMQAVFUe2blTPuu4+9X+eQJGULclr/I3ydw2MQzKx1EnvvrUIo0oOmmE6oHlX2HDs9TVDwky23qj+80/VL4CVGgC2kgQ2+QxyntF42JwK9WD18dmb6IOPKgkg7kb328Dn4WmO1h/WJjmgTHQ/xPUP0EeCqhndxeLKkuQ2cIgHnI5qrflurvXm5YNAWndUzv0bzX4IpkDOkwOlsSpkow+vqpSsd+Wb1wGRer4WSqHtK/JBpKKxW0cV4b7moyjwd/RNeoF7oGFBETTo2KVA7vpJ5gjryfHGVoZGcQBlf0JqQujmTKfXsDj90L5tjPAhdLZHH5RX/Epi3jIKq/+tbL8eaerbfHYbyMr9yY1/yvWrwsRN2xtbYDbk58ENS6AaT7dvkPGHpy6rEwLU5Dq1RFSuegZ5gRbML45grwfdZW4H2MnxCmvUTS7YvQzosw0GnJYfJkOAAeVvwD1OGb4aq/QlGuzsaTAXOv0G7Cx4xZnIyE/wN8WpcRnqK0ai/I9Ppp1BaZqE99344Ji/X7bTGigmhuWYFWgc8kV6KRGYnKZLSukaDj8KhEYT8Ry4XFDBrNFptWgxAx84yI9BIu1BD1ImP8mmEXsJkOW8lyf244aQLdf988XuXz2HSSJGBuwq3ZWhctmI8qkoVpgyP3bG/Fj/eQOSbzBpn517ni4ggUt5pDx+r+I1UU5pzOxBjaVLkq+rMGUfxTRrUoA/zpKwI/S+jXcIohZw47WaQM4+yJKoAgYcbStlWoJcOGqcmSaTKER04UyinpnottPKma5iPa5GL+uGBsPJemHFL7udGulJ8Iv1q+SNSGUt94U23Ja8/zHTQQarlg/gbjvtf72yEH8Rep90QwIgr2mdQLisWVoOcoTmDgjvIhgRfpIPFMCZHw/SY3LrH1U09Xw9UIlDEaEohyEE1Le9Pfmeggif6eOUx5YDsk26Cam3/ESSfkwFtFCsQi8BvA5FgPXegDhkHxzisjuugzz0PPnDog9YD2U2qNw/h+/lgUwWjPl8rk3WZV9baULSTjOG3zboxUGECfvqdCa6maXN0Q8GlyA0oaT9SBMIxqccJQ01jP74Ce8egYZLZ9EpEaTmcjP1wIXc469ygipFlgzm/pxZZng/IZC6VcDbqHgPeb3Hsznhv9T7+DwQhXHQI2IpkBonG6+q1wYW6ZnFTKItvq58HXiekcbTVE6JwCbIpJHFoPvQhRzB+q9FEZwrTxyHVIbFWD75PidN5AGT+/2t0kELgk6nfgopHdH3kiLGTun3emxG0o11yrPjfhZroI9BouFZFzbgxfz9YiCmCSYUKR4yMYTXRBzjI6n7qYvHxzZOZS2bLQ2mJfApLjvJDe2o+Ax4tjAg+LGsmEQZvbP9+kA58rpFZN49GyL2F4zaicPCuCjpA1sIPwU9CdNjI1QlgzW8p8kl8Zb/k8rfi6hk5UnFCociea53J9HBfngH+40aTR35sCDPD1Pto5E2OHYshaANBaNIONhYoWAmyTcbeno/3LQZUMj5hudFxMfJNcMzUlBtBOKDssunnlx6GFP6OB3Qa12/RihCvTmGlQjtH+kYfVu10ZZbv2vDjqq7cRYuzzNgrh9p8GHENlGwZjHCh8DbHoNcOYvy2EvJakna9ZdGAooIq1Tk2WPvty4UiEdM81kwGxbt8qYQ/OuZK5jcvwg+AOgvLl/jWcGRqmPUJmvEqqkvKzv3deh7GDVnjPSzs4DEtVtnFmE4mF1rCRSjdbdjB/IyTE26Mr0VCD1Gg6isM7P2+u/ZJJ8qVuMgMP+7CurO0EJBh8NU7vs5P5uy2WVeYssXt+cJx97dD53Q2bP8jrpB/AiP9pPZT6hS4CySmhyinSheo2xraA104dw4XKlGEAisO9hFgodjxXJPYac/QxqXojWcHzIzfEW24YbeVJxhE5c/BddYPfed14eFBk/G+jOApap6ITYuLDYIh4OrCgQijrjuHz48CN+cTv7tmJkjlY9CMI4LdE+Oqm5C+GqA9u5fpvYZtu87ieGRtv7Yepp2kiB3zI1k0jT8KL+rV6fECf86uF20mZYwa6IfrtP/qMAAIkFtKNHqbq1/k/48UvhzVQ3QTmDOMh4cmns+tVTh97I8jRD9nztD9Mekoo3U8EaaJVu8/+JGwh6QbynmHxXER21IKevXQI7GyS6HglQRveo5aMZmM9G9z1Yejdq00C/49f3JP1t5wEO4ng4c+FpvJtO3+RaiGGdAvHbpwtstUqe0kRSVkw0lguS1zqepmmZzinr58i1AMkJ8lrLb2A3xWadXxDfu7uAGDrwHS0DUOSpkjWiqIneqxxN1dmRdnmHY+BNuIg+iI1lZ/C6MktMMByTKSFPL8x81dXfO2qchQwqYtcpXlKoO7AceG8HtLiEuGdBg1v7uJlAZZG/bFEyFwpVyPyAKAB131FF+G+DI62czl3Xe6HRPLO8dSPTy4rj2Y5wxDQdBeKC7agGEnTC96H2CnsURrNNIFHt+/j3uNJaH5IK5vNwOpHpk34tokWjJYy9vom5Bj1eYS5AJL4JVZMla0iWa3dcvas7DV8q1QQORdBqUx8AoXbP9+oIb/0AQbAGOeC/bAJ2KnWkyCxxHqOPxNE29OoXMUg9klVkXHZ5M2zy7XhaewJQTCHcouwi227ZngPJwhm1C4xjo9rDp2xky0LKXlJIYJ7n3t1J+TVW0KTKhhNHmx5cDVcMPz+gQHZI//J0E4hNs/dJfmh6F1ug96x29YBruEL6+rGEcRqFajak/HWmk1G1ZAMokpQnO3p9srfRjmVdTNZwpUygoEnoWeQ6p5tWkHxJBHCLRcJQDkF0zOn97VtaAhTTFCG1w0111E26R4XbHmEPBbuNi6Oe3Ak2KRwRDkivZg5sYAlA8Ov+AFot6L+sslBaLXHNGxgwBH50cpmxPvJYuNfO1TAHZu3l54mglvdM1iyHdb64yDR0kNhMWGWFeMuWKydnjV6Qvd+ZWnPN/PPLCclQujhnWT6Vn0INrNSaPP9zv2n36T0RByDMDuWEFcaaCcurfbnjFLHqbPs9iYpwP1Ky+/GGqmFQPczhhgJEUfxfXnbIf1ZqsqxSZOWDjvp8nBBRPxdasMQFEFPd2pT3arsawVSzcL5NO5Mn2EeZ94z6zW/8kF50rAo9pKuWuqO2POIJdoiQlnzg4m9Gbw9WwXtgCvboT5ngl+7Q7nNXGD/PPRGbz2jQjBAMA8GA1UdEwEB/wQFMAMBAf8wDgYDVR0PAQH/BAQDAgEGMB0GA1UdDgQWBBSWjGo3Dos5kYg1FXiuoBzoxohl3DALBglghkgBZQMEAxMDghIUAMGJCM8bdlfpZIod5wYkZ/70Zmj34Tg4gJUvjpRYodNGXG1v1ra2tJlQ+7+08BZtSjQ73h+5SharhL5jI/0TVZN2sHsmvfl8CcERzOvrb/Uz759Yh9hxM8iiboZ2zxBzjx1BKkKLMY7qt3h97uEh7E2uHY19abBhORBSBo6uLM8Nad4tZveO1M8koR7BSE7H0NIlSXNLEQiv2xSQfbSFin7IQf1bUwJULuET9371NYjmfQGNG9yhTlY5X5+MDt8b0KeUjiTPZz0OeXW0AdZfmBx8dgSxU4TYM2RaSHGPU4Mz40tLP8uUQLE6HBRicJJrL7syOdrDG9ZVU+OzUBo7iX0qzqsiqrBE7seNVYvMt3XUQ2yX4/rXpbg8ln5n+mHjRdDoTgvYp13SHEKbGIchpvwb75xtQguPCZ9DEKd3ovlFYysIqQWj6ee3BJwQe/92oPoMQmCxDNEB5kL48qLOru6ezVS+KGUblIrE9+8Xi+CVRZMcf1vF6tXInx1PzN9mdW8WbRl7GZBVsw0qP+/9fjVsaV3Hm2xOlMvAwITOH4wDmQK2nhufjHByzQ+/vjTAKpc4kFIko2umkO4W6QKn2cNqshXSUG2iMApYMDV8RN1X0CxcDbA2OtE/3j5tZLVkmlqKkawfC0zE09PsUDiz36r/+drPzJTNC9FE2gVA/qD/C1E1TeU3GYONs9gREIWQh6F9dNr8CEKuzFqjUFlQFQHDToEQAbN3nkKbH17haQ0dXgtw12W1N5LF1wvgKAvnsA65aeNXG32fQHbKq3NL7Siozd6ZsyNwwohicmC1Ds7SUrabQmjFCZg2EjoUz+iTlcUu4tqaEUbsHQviN6pMtDINOgdXclJml3yVBjZp7+Rk6nyemXMpw8NnUXMiQHt1q2y8pNr1fpo5f/EUfnlqFfhr+FRuoKcksPX4E2O3HzEO7FKmJdfog0PkeJ2Jiu/rWhISfYFXJlwZKgmipYxC6d/lqwPUuiSOxfQ/iJebUBcXYg0awkWvOwrd0Xt1WtofCGQ9acmKrFWYMI1o1aE6huJd7/tgSHc0mGlWEP9Qm9ZqzkeeMAoclAjCKjP784tcvL0ZDyKCKNK5r/6JFhmyG4duX1wdv+3Enaw1IEFfzngEawasRzLdBSV2FnFDA5QBOwj6559hZozZD81OLwWceYu66wcl/ktbNmDRaOMomujq0hr+vwvdVFTTBmgqbfrCJicXQygMigj7o0nFDVOnN1U24IJ9kPfo76Os38g2jp5VuGmC3Y8UzLNzm9+7OrqF3xXZvYtvYNaf8jeMH6UKtj2g9CxJj4FbSutepy0aT4/DclUDNsv5otli14nsu3EW6EgxyA/6nr8ZJ4GiCdj94+UZpJpi3+Wk8sLUZbB0eg6yO2fLrQo2uecj4hbFEaa7ds4bMAWuqaCJ3UUyPwFDVN9DdM52IvyVQXvnXgy/Z13gJLLFd6DW2d/P2xvUecppa/PIT9xLHbhYw1Lq8bIRhIyVxlTDIxEXZ7Ugs3bMh9BY1AjuUikvZA9+u65mDeeQleI58uYOxGuMTfnz1wZeYJ4yHTcUMs+A3rq+SKZ514ysK3SmzcLcs6M3ExSGveGnIHY5S86kfBSnbstSS2T/VizWEMPVn+4z2+M0Ywot9nY33y9JkVeHW0T6Ns5uZB9e4040FqCiZxjp6XqOXWTzOwA9uFoboFbO7XYadMWERuD38YUmPsRlW3ds0xuMH8k1VKN5ixSUp7Vgrn8AiGkuqrGG3mMLr6MdYeW/JavD5PyySDPHfIjjAo3yOpfxS8qztj3OwYLgm385qx75d276AbxAxfNMADamdVCHJUp+hLQVFK0PK4VoCN/3xwuuGLBG5kdjCzBn9PactGYfk13X6yaqArKF7Cxe8MW+oV7BW6+KWa9pcwGQjcM5QxqgY6wh5Wh1Wj8YAZL2fgaE4ODMIswbInkLsaQquRelAuz3H1IS5tJYbCyi3+d75gFy0QEMIxsc2+wvOaC3Xwto78soFvAfGFSke+sGQtDKraFeqJZayID9+q9TNzEv6/uVr2vR8hCagAYHY9ThEabizsLgggUa4dkwMjJGRhD+SC2bMJzf7lzdEXdTlxnzxOgDPJlKZ5Hv8XElmv/maw93AHefC8NMyH9myx9bHbAKnqkUdYui1ORNQymNDJLOWX4VysjVVSrLpcKzciGj2M7ZATKDv5M+E1oVH2UFZslsVwBY5CYPsyagEgqxp9oICD71073xl7c4tFXD4v48JpaJP9qQs9RXjyxYIxQN7yZB3rSH1bfd065jgMB92b1vHo6igtE8+WmFCiwT+EGvW8FcUehks3T/im2Dp+rBCLn4XU/yWQ1ETmNFiHyZNVz/0qIdcjusk/XNopbw9xgeWXmEbIBBZ8sPgp20J83Soszm7VOdHf8z247kR+zAyGaFOHPu0ISn/sNq1F4S7iRZBZaMUhWwH1qCQdWmFF5/WxSsqFkyYuCOK3AogXc5tkaYI3P/U1J6h6LOkGkr3UVrd7XehmV/SGWmXTKskYqGQFmdG1/HYLB2ulaaJDUVHxxp37ciroKix90DSaHgX3C2t8biTwSmCG7Grvurn8NZyAoR1tOOdiGRTsJ86EbHv37t/gBAjdH6ZV+D++jq780t4FYU/+C5phsDX6iWwNPvR6daSeq9NTPBmJiUvT/xTvGz7/naTLQP6QGu8KOxfmLHb402zayn9xyTSsZ8aAxwv4ySZyzMPsUzeXZCkaPQDp0AocVt/NxcBmWRNExd/I+u9SqhmFZIshTetA4efy/Hr8ghQf9IoTZoOWKrvuhLhAyZM26fb09OnR9vQwHuCW3zYeNNFMztTPL8btEhTR3EwV0xQ46+P/CcqxWnZrnzTHp+HjRwmn5ubNbqptVR2nlB7yYBC21w1L9y3RST8RVY4bTQho7zPVY3P2Vg9+QMMDU6ewc9VXdxYg1JW3zBWgRrnzOmPxez+s/pag2+e9BVd123wFnXN20uIuhAJPjIwN3UxTcXXYLV2P7mSmciC3aAG5CdhP4jdOvUv3ugcVrbTJ1QK8QdZbghw7+0wcEETqR1TI+Ze+xghG11bukyc3CzWrcoerVARpZZzUjHWJzJn6AgNuO9uUM5t4U8lpQBhwLPrBRl6IoPvSUoGXBPUqPAMOrmU3WGymCRotY3H9QRCe7CFr4wUCUUcuooVBaVF9p4HTzGMZ6zB3f6MVgWkJ1VpaNQpPleqZMBn94zfdP6bUlmAMrLoAiNtgOpe0NveP52BwypcizdEap9Wpkw16ruA6B8gHzZWfThMB/1Tu81to4N5T3zdL0fBLxuL/pKoYSgQ9eWmol3GtcBGR6O93dkIs1MIzoA4P4JlnXaliMKgBnHe24Wzla90rh4aXRy3yjEH3TNrl0jaSh5b0bId4w0B4XiqbBox/z25lrpDT9V2hhwX9Vhch7AH6Sj43dlIUdWj9Mbb9/ayFgUTmNgZE5K4UXRmUbnJBbvLCdBJ3tJrHWL8EYtQCW2cwJQKwFtzTk/REERrtHSCUc6AwaEv+9AQ1dcl8E1mn7YW5Sl9XvhanUIXhvoJ8W3sVcoXjzJTFAIT4cLSg0hxF293dqDEB0qJZH1BqA4u/l+jzxbjYUDU0t5IfcVF8V3vzAvsIKEWUbIqCJTBVCSEQTjGzxZDNZG13WdjCD9gWxGTLhMQtTKn7oxrMxZfYlO9OhEVDZnAMiEbDLOOBiZV12tai20YxvKBR/SbpifnTMHXA1k+TGwOkf9YBXxUvnZWzhN68dHDIYpDKdtITl055ArhG+sZBO0xvxGZSRRj+8v1NMTiuq2QidHxe0AT+6dnLIRjZRKmZHP9SVnnwguk7EK9e4btYav3oA/MODPVXUm5tuUH+OpLYqXanjFmbZvFALQf7nNrDMv3zfN1jGevEc+juyxDZK+8X5oe2myPwMab3tJyMPxemzY3w1BjdZRkVYh+pYC2RumLy5EtSpKEFVK28/w1bc3jzTayONasasePrEkTx4V6Op9JQ+tVHfF2MvqHuag4fOzO1GJykeYB9ou4gEEWWXXLTO6e9NRSNVUSRPsh5RaYC9JaGiJv7cew4Crpjfy0qmCI8uVVow1hm4+rs+BAJIUAs2w8z9sYb9fGnREh+Ue3rLPowTRYh+2Aa/mQ37z1QYEU99xnK479mEd7HglPapz+s8dnj1h7tVCQ5W9/ia1dSLQ3G7UXE0iM1ZDx8Fat03SXD1zhCiw85Ku+5H1O3mLLCRaCtlx04mTxF4uOtUzd9LuFXF5Nik6v/pZPuakgSptRgGwJISaISDZDod3M6eQDEpa8VgDYUzcudth9TTwe8Q8Ep2Jrud1DwAlupfA+cL207X8RLCK3S10luMU36Te+7pId0SVeAcH79KWBiHtWKu7nxiJZDllRoJSK1LzDEU7pvG2hngsjS3M5it0a/k/wur8h7mhnPvt7o6Deujh1wyrUbtk7C63ZiCMNBC2EWN7NO9mY8Qi9tM1IbiT2TyAgFX6SKEIsUfsYWWbqhna4KL586Brd2JzYz0/95ynjTjF7VRTcPpTevcsmxsOkinkd2EF9y34X2lF5PkPyHmUvTNbwVKfmza7Pn1ESu/jyHnMv9EROkCEa8VLL5ipMZ6T5C0tmbIuIjIxbASHAK+I6Dm8zKReMJ18SkmWrJOiWW73P4uWdGUVZSxVXafcE+XG2kHsr6GOBihJxTbQXa/mspWUjcPirQo+Evy9oS2IQTDXNiNs4mP7LS/qR2EK55EJ5vGQwh/NmQUgo1jcuVCtNe8twST6Vb1nq89r3Na7BiQcjdJhf/s/RV9/Cpo5cPiRwQdRly4ijKCBpE5sK6txrVhodJgCSqI85uwBWQLHa0OAjeRi8rnk0qsp9jtR/iTg2a7WrPMQ7q8oS36esFrA+8M4kou3mPEf8d0IvE36g1OYq9d6OPQziMfqgZfA9dRSMvKjrZNbmmPZx762gOUjOu6wfR8Aac12+5Hwht2iEm2zQEcTuIW4oim0PwWll5kuwaqAbFJFDu9hWgy+uYYK4fHqEzFAuNzTEwNgldy1BhiUbzQJYToraY4LUHLflRNm0y4asNVNpgTYpfiFB4sjDZqXlwPgY73TDggRcwT1jqG5SWkke4a2bhnGAOXk5bG0FloKbkNgXNiaZeGYigr8gE8fVIb8gImVimHmLW+th8sDfpYDN6gffFevS+GOmnMdAvNCUhVTwWXyrL7EN9tkI8JnJa72L1PbCafoH6K+Y3aTd6T08gTQuymaHXfZygnG6cSVeeFyZnA34mTkl5TEmOTB5o+clw3HLCdKWWMVgdlRpbLUY/ERHTyG7SMc9sHS5j1DGRcfzOZBgFyWhk/ZcQQItd7imZV6xyi06KZswu7RZYOXbfHvr6vwgKoUk8DnQJaTs7XAylwJmpNd99g0SVdDH4cKlU4notfEqpAcM+f5m9Kn3ZO02cxr/2MdSkCB/Yn6EzXb0ya2/Wtzgb83n3o8/qmGcWm/82c+YuhKXKhXjqV8qYrKS3t38ECQhlCjGCZHUODU2tsuqY1TqeJU0SZSGqLjwVnvB3H0KkX2AJQPov2AYwwSzrEBpQR03vsiQlyNDeCVRl5DWFKFlt86vWH4RcueJzNpW2WkvcrAcF8XDSXBPZ7usSjgn5EhI4C7H8j3V3UK/EqOaBbWJNlyGRBWahUZH3thoxeZQMBVJlSoAb4xAXRWRqzRDY3Frrumig2WinikQG/575jTN/IiRkzcZbhOAjYNxr8E11f8nIF+gTik2W1m9q/WOdqf1Wjv7GJX31bqUYzKxtp3ImhWA37J6SPx+Jd3e0HXTgT45ByyP2kHiYFQu9e43ngorenwQarUKfNKjqzSuppaoMLsdK8GIblQQ1iV4KJokpGui8QVamrtAoeBpWk/7+2U9vLL5vI3Z6rSVqyqrT2mj27vJRt/3hP/GWs3HWtBYmOEseLlp4o68Z03+4AbQ+KuQEFRNBJg0jY3110eyQOV8w27szzy5VyhsH46WVhiD4/U9ZeSXVTuFJRbQopdpl1qpR/1/BDa4ZekQmO5R8189BSGkQPZnAPi+1zGCQ0nQFuAgbe7x1Bde62z5ukNIVuEhZPXAxAiOj1IUmWGi9UIHTZDaGqDmr41TG+pxhknLlOkuMrQ/f8AAAAAAAAAAAAAAAAAAAAAChEUGCMsMTs=",
];

/// The members of a configuration, in the order they are read in.
const MEMBERS: [&str; 5] = [
    "apps",
    "security_level",
    "trust_unlocked_or_unverified_devices",
    "roots",
    "status_list",
];

/// The members of an app in a configuration.
const APP_MEMBERS: [&str; 2] = ["package", "signatures"];

/// Where a key is kept and its attestation made, from the least to the
/// most guarded, as a key's description numbers them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[non_exhaustive]
pub enum SecurityLevel {
    /// The operating system, in software.
    Software,
    /// The phone's trusted execution environment.
    #[default]
    TrustedEnvironment,
    /// A secure chip of its own, `StrongBox`.
    StrongBox,
}

impl SecurityLevel {
    /// Every level, from the least to the most guarded.
    pub const ALL: [Self; 3] = [Self::Software, Self::TrustedEnvironment, Self::StrongBox];

    /// Its name in a configuration.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Software => "software",
            Self::TrustedEnvironment => "trusted_environment",
            Self::StrongBox => "strong_box",
        }
    }

    /// The level a description numbers `level`, which it reads as 0 to 2.
    pub(crate) const fn numbered(level: u8) -> Self {
        match level {
            0 => Self::Software,
            1 => Self::TrustedEnvironment,
            _ => Self::StrongBox,
        }
    }
}

lunarlight_named::named!(SecurityLevel);

/// An app a check takes: its package name, and the SHA-256 of each
/// certificate it may be signed with, the one it is signed with and any it
/// rotated from or to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AndroidApp {
    package: String,
    signatures: Vec<[u8; 32]>,
}

impl AndroidApp {
    /// The app of `package`, signed with the certificates whose SHA-256 is
    /// one of `signatures`.
    #[must_use]
    pub fn new(package: &str, signatures: &[[u8; 32]]) -> Self {
        Self {
            package: package.to_owned(),
            signatures: signatures.to_vec(),
        }
    }

    /// Its package name.
    #[must_use]
    pub fn package(&self) -> &str {
        &self.package
    }

    /// The SHA-256 of each certificate it may be signed with.
    #[must_use]
    pub fn signatures(&self) -> &[[u8; 32]] {
        &self.signatures
    }

    /// Whether it is written as an app is: a package name of two parts or
    /// more between dots, each a letter then letters, digits and `_`, and
    /// one signature or more, each once.
    fn holds(&self) -> bool {
        let parts = self.package.split('.');
        parts.clone().count() >= 2
            && parts.clone().all(|part| {
                part.bytes()
                    .next()
                    .is_some_and(|first| first.is_ascii_alphabetic())
                    && part
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
            })
            && !self.signatures.is_empty()
            && listed_once(&self.signatures, |_| true)
    }
}

/// How Android's key attestations are checked: the apps taken, the least
/// security level taken, whether a phone that is unlocked or did not boot
/// verified is trusted, which it is not by default, the roots a chain must
/// reach, Google's by default, and Google's status list, where the caller
/// hands it over.
///
/// It is built once, by [`AndroidAttest::builder`] or
/// [`AndroidAttest::from_json`], and a configuration that could not hold
/// is refused then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AndroidAttest {
    apps: Vec<AndroidApp>,
    security_level: SecurityLevel,
    trust_unlocked_or_unverified_devices: bool,
    roots: Vec<Certificate>,
    status_list: Option<StatusList>,
}

/// An Android key attestation check being configured, which
/// [`AndroidAttestBuilder::build`] checks.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct AndroidAttestBuilder {
    apps: Vec<AndroidApp>,
    security_level: SecurityLevel,
    trust_unlocked_or_unverified_devices: bool,
    roots: Option<Vec<Certificate>>,
    status_list: Option<StatusList>,
}

/// A key attested: the key, for the caller to keep under the user and the
/// phone, and what the attestation said of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AndroidAttested {
    key: PublicKey,
    package: String,
    version: i64,
    security_level: SecurityLevel,
    factory_expired: bool,
}

impl AndroidAttest {
    /// A check of `app`, with the defaults: the trusted environment or
    /// above, a phone locked and booted verified alone, Google's roots,
    /// [`ANDROID_ATTESTATION_ROOTS`], and no status list.
    pub fn builder(app: AndroidApp) -> AndroidAttestBuilder {
        AndroidAttestBuilder {
            apps: vec![app],
            security_level: SecurityLevel::TrustedEnvironment,
            trust_unlocked_or_unverified_devices: false,
            roots: None,
            status_list: None,
        }
    }

    /// The check a configuration's JSON describes: an object with `apps`,
    /// a list of objects of a `package` and its `signatures`, each the
    /// SHA-256 of a certificate in base64url, and, each where the default
    /// is not wanted, `security_level`, its name,
    /// `trust_unlocked_or_unverified_devices`, `true` or `false`, `roots`, a
    /// list of certificates in DER, each in base64 with its padding, and
    /// `status_list`, Google's status list as it serves it.
    ///
    /// # Errors
    ///
    /// [`Kind::Configuration`] where the JSON is longer than
    /// [`MOST_CONFIGURATION_BYTES`] or is not such an object, a member is
    /// not of its type or the security level is not one there is;
    /// [`Kind::AndroidApps`] where a signature is not 32 bytes in
    /// base64url; [`Kind::Roots`] where a root is not a certificate in
    /// base64; [`Kind::StatusList`] where the status list is not one; and
    /// whatever [`AndroidAttestBuilder::build`] refuses.
    pub fn from_json(json: &[u8]) -> Result<Self, Error> {
        if json.len() > MOST_CONFIGURATION_BYTES {
            return Err(Kind::Configuration.into());
        }
        let value: Value = crate::encoding::json(json).ok_or(Kind::Configuration)?;
        let members = value.as_object().ok_or(Kind::Configuration)?;
        if members.keys().any(|name| !MEMBERS.contains(&name.as_str())) {
            return Err(Kind::Configuration.into());
        }
        let listed = members
            .get("apps")
            .and_then(Value::as_array)
            .ok_or(Kind::Configuration)?;
        let mut apps = Vec::with_capacity(listed.len());
        for app in listed {
            apps.push(app_of(app.as_object().ok_or(Kind::Configuration)?)?);
        }
        let mut builder = AndroidAttestBuilder {
            apps,
            security_level: SecurityLevel::TrustedEnvironment,
            trust_unlocked_or_unverified_devices: false,
            roots: None,
            status_list: None,
        };
        if let Some(value) = members.get("security_level") {
            let name = value.as_str().ok_or(Kind::Configuration)?;
            builder =
                builder.security_level(SecurityLevel::named(name).ok_or(Kind::Configuration)?);
        }
        if let Some(value) = members.get("trust_unlocked_or_unverified_devices") {
            builder.trust_unlocked_or_unverified_devices =
                value.as_bool().ok_or(Kind::Configuration)?;
        }
        if let Some(value) = members.get("roots") {
            let mut roots = Vec::new();
            for written in texts(value)? {
                roots.push(root(written)?);
            }
            builder = builder.roots(&roots);
        }
        if let Some(value) = members.get("status_list") {
            builder = builder.status_list(StatusList::of(value)?);
        }
        builder.build()
    }

    /// The apps it takes.
    #[must_use]
    pub fn apps(&self) -> &[AndroidApp] {
        &self.apps
    }

    /// The least security level it takes.
    #[must_use]
    pub const fn security_level(&self) -> SecurityLevel {
        self.security_level
    }

    /// Whether it trusts a phone whose bootloader is unlocked or that did
    /// not boot verified.
    #[must_use]
    pub const fn trusts_unlocked_or_unverified_devices(&self) -> bool {
        self.trust_unlocked_or_unverified_devices
    }

    /// The roots a chain is checked to.
    #[must_use]
    pub fn roots(&self) -> &[Certificate] {
        &self.roots
    }

    /// Google's status list, where it was given one.
    #[must_use]
    pub const fn status_list(&self) -> Option<&StatusList> {
        self.status_list.as_ref()
    }

    /// Checks `chain`, the certificates' DER the keystore answered for a
    /// key made with `challenge`, the key's own first, at `now`, its
    /// signatures through `verifier`, and answers the key and what was
    /// said of it.
    ///
    /// It is refused by the first check it fails, in this order: the chain
    /// holds 1 to [`MOST_CHAIN`] certificates ([`Kind::Chain`]), each read
    /// ([`Kind::Certificate`]); the first alone carries a description, which
    /// names the app once at the most, names `challenge`, lets no other app
    /// use the key and says the keystore made it
    /// ([`Kind::KeyDescription`]); the key is kept at the security level
    /// taken or above ([`Kind::SecurityLevel`]); above software, unless the
    /// check trusts an unlocked or unverified phone, the secure hardware
    /// says the phone's bootloader is locked and it booted verified
    /// ([`Kind::RootOfTrust`]); the app is one taken
    /// ([`Kind::AndroidApp`]); no certificate is on the status list
    /// ([`Kind::Revoked`]); and the chain reaches a root ([`Kind::Chain`],
    /// [`Kind::NoRoot`]).
    ///
    /// # Errors
    ///
    /// The [`Kind`] of the first check that fails.
    pub async fn attest<V: Verifier + ?Sized, C: AsRef<[u8]>>(
        &self,
        verifier: &V,
        chain: &[C],
        challenge: &[u8],
        now: Timestamp,
    ) -> Result<AndroidAttested, Error> {
        let x5c = match chain {
            [] => return Err(Error::chain(ChainError::Empty)),
            _ if chain.len() > MOST_CHAIN => return Err(Error::chain(ChainError::TooLong)),
            [own, above @ ..] => X5c {
                own: own.as_ref(),
                above: above.iter().map(AsRef::as_ref).collect(),
            },
        };
        let (own, chain) = certificates(&x5c)?;
        let description = described(&chain).ok_or(Kind::KeyDescription)?;
        let application = Application::named_by(&description)?;
        if description.challenge != challenge
            || description.for_all_applications()
            || !description.generated()
        {
            return Err(Kind::KeyDescription.into());
        }
        let level = SecurityLevel::numbered(description.level());
        let guarded =
            self.security_level == SecurityLevel::Software || description.generated_in_hardware();
        if level < self.security_level || !guarded {
            return Err(Kind::SecurityLevel.into());
        }
        let vouched = self.security_level == SecurityLevel::Software
            || self.trust_unlocked_or_unverified_devices
            || description.booted_verified();
        if !vouched {
            return Err(Kind::RootOfTrust.into());
        }
        let (app, version) = application
            .and_then(|application| {
                self.apps
                    .iter()
                    .find_map(|app| application.version_of(app).map(|version| (app, version)))
            })
            .ok_or(Kind::AndroidApp)?;
        // Every certificate of the chain is held to the list, the key's own
        // among them: Google revokes a batch's key as readily as an
        // authority's.
        if let Some(list) = &self.status_list
            && chain.iter().any(|certificate| list.revokes(certificate))
        {
            return Err(Kind::Revoked.into());
        }
        let trust = Trust {
            roots: &self.roots,
            unrooted: Unrooted::Refused,
            keystore: Keystore::Hardware,
            status_list: self.status_list.as_ref(),
            models: None,
            now,
        };
        let attested = rooted(verifier, &trust, &chain, false).await?;
        Ok(AndroidAttested {
            key: own.key().clone(),
            package: app.package.clone(),
            version,
            security_level: level,
            factory_expired: attested == Attestation::CertifiedExpired,
        })
    }
}

impl AndroidAttestBuilder {
    /// The same check, taking `app` too.
    pub fn app(mut self, app: AndroidApp) -> Self {
        self.apps.push(app);
        self
    }

    /// The same check, taking keys at `level` or above.
    pub const fn security_level(mut self, level: SecurityLevel) -> Self {
        self.security_level = level;
        self
    }

    /// The same check, taking a key from a phone whose bootloader is
    /// unlocked or that did not boot verified. Such a phone's operating
    /// system can name any app in a key's description, so a key from it
    /// does not show that the app is the one it names: take it only where
    /// a key of a genuine phone, whatever app holds it, is enough.
    pub const fn trust_unlocked_or_unverified_devices(mut self) -> Self {
        self.trust_unlocked_or_unverified_devices = true;
        self
    }

    /// The same check, its chains checked to `roots` in place of Google's.
    pub fn roots(mut self, roots: &[Certificate]) -> Self {
        self.roots = Some(roots.to_vec());
        self
    }

    /// The same check, refusing a chain `list` names a certificate of.
    pub fn status_list(mut self, list: StatusList) -> Self {
        self.status_list = Some(list);
        self
    }

    /// The check, where its configuration holds.
    ///
    /// # Errors
    ///
    /// The first of these that is wrong: [`Kind::AndroidApps`], no app is
    /// given, or one's package name is not one, it has no signature or one
    /// twice, or two apps are of one package; and [`Kind::Roots`], roots
    /// are given and are none, or one is given twice.
    pub fn build(self) -> Result<AndroidAttest, Error> {
        let packages: Vec<&str> = self.apps.iter().map(AndroidApp::package).collect();
        if self.apps.is_empty()
            || !self.apps.iter().all(AndroidApp::holds)
            || !listed_once(&packages, |_| true)
        {
            return Err(Kind::AndroidApps.into());
        }
        let roots = match self.roots {
            Some(roots) => roots,
            None => ANDROID_ATTESTATION_ROOTS
                .iter()
                .map(|written| root(written))
                .collect::<Result<_, _>>()?,
        };
        if roots.is_empty() || !listed_once(&roots, |_| true) {
            return Err(Kind::Roots.into());
        }
        Ok(AndroidAttest {
            apps: self.apps,
            security_level: self.security_level,
            trust_unlocked_or_unverified_devices: self.trust_unlocked_or_unverified_devices,
            roots,
            status_list: self.status_list,
        })
    }
}

impl AndroidAttested {
    /// The key, for the caller to keep, which checks what the app signs
    /// with it afterwards.
    #[must_use]
    pub const fn key(&self) -> &PublicKey {
        &self.key
    }

    /// The key, for the caller to keep.
    #[must_use]
    pub fn into_key(self) -> PublicKey {
        self.key
    }

    /// The package name of the app it was made for, one the check takes.
    #[must_use]
    pub fn package(&self) -> &str {
        &self.package
    }

    /// The version code of that app when the key was made.
    #[must_use]
    pub const fn version(&self) -> i64 {
        self.version
    }

    /// The lower of where the key is kept and where its attestation was
    /// made.
    #[must_use]
    pub const fn security_level(&self) -> SecurityLevel {
        self.security_level
    }

    /// Whether a certificate of its chain is past its end, and was taken
    /// because Google says a factory's hold past theirs. A caller that holds
    /// every chain to its dates refuses it.
    #[must_use]
    pub const fn factory_expired(&self) -> bool {
        self.factory_expired
    }
}

/// The app a configuration's object `members` describes: a `package`, a
/// text, and its `signatures`, a list of texts, each 32 bytes in base64url.
fn app_of(members: &Map<String, Value>) -> Result<AndroidApp, Error> {
    if members
        .keys()
        .any(|name| !APP_MEMBERS.contains(&name.as_str()))
    {
        return Err(Kind::Configuration.into());
    }
    let package = members
        .get("package")
        .and_then(Value::as_str)
        .ok_or(Kind::Configuration)?;
    let written = texts(members.get("signatures").ok_or(Kind::Configuration)?)?;
    let mut signatures = Vec::with_capacity(written.len());
    for signature in written {
        let bytes = decode_base64url(signature).ok_or(Kind::AndroidApps)?;
        signatures.push(<[u8; 32]>::try_from(bytes).map_err(|_| Error::new(Kind::AndroidApps))?);
    }
    Ok(AndroidApp::new(package, &signatures))
}

/// The app a key's description names, its `AttestationApplicationId`: the
/// packages that share the app's user, each with its version code, and the
/// SHA-256 of each certificate they are signed with.
#[derive(Default)]
pub(crate) struct Application<'a> {
    pub(crate) packages: Vec<(&'a [u8], i64)>,
    pub(crate) digests: Vec<&'a [u8]>,
}

impl<'a> Application<'a> {
    /// The app `description` names, where it names one.
    ///
    /// # Errors
    ///
    /// [`Kind::KeyDescription`] where it names one twice, or not as an app
    /// is written.
    pub(crate) fn named_by(description: &Description<'a>) -> Result<Option<Self>, Error> {
        match description.applications()[..] {
            [] => Ok(None),
            [named] => match Self::read(named) {
                Some(application) => Ok(Some(application)),
                None => Err(Kind::KeyDescription.into()),
            },
            _ => Err(Kind::KeyDescription.into()),
        }
    }

    /// The app `field`, a field's content, names: an `OCTET STRING` holding
    /// a `SEQUENCE` of a `SET` of packages, each a `SEQUENCE` of its name,
    /// an `OCTET STRING`, and its version, an `INTEGER`, and a `SET` of
    /// digests, each an `OCTET STRING`, and nothing else.
    fn read(field: &'a [u8]) -> Option<Self> {
        let id = der::whole(field, Tag::OCTET_STRING)?;
        let mut fields = Reader::new(der::whole(id, Tag::SEQUENCE)?);
        let mut infos = Reader::new(fields.element(Tag::SET)?);
        let mut signed = Reader::new(fields.element(Tag::SET)?);
        fields.end()?;
        let mut packages = Vec::new();
        while !infos.is_empty() {
            let mut info = Reader::new(infos.element(Tag::SEQUENCE)?);
            let name = info.element(Tag::OCTET_STRING)?;
            let version = version_code(info.element(Tag::INTEGER)?)?;
            info.end()?;
            packages.push((name, version));
        }
        let mut digests = Vec::new();
        while !signed.is_empty() {
            digests.push(signed.element(Tag::OCTET_STRING)?);
        }
        Some(Self { packages, digests })
    }

    /// The version code of `app`'s package, where it names that package
    /// and names one signature or more, each among `app`'s.
    fn version_of(&self, app: &AndroidApp) -> Option<i64> {
        let package = app.package.as_bytes();
        let (_, version) = self.packages.iter().find(|(name, _)| *name == package)?;
        let signed = !self.digests.is_empty()
            && self.digests.iter().all(|digest| {
                app.signatures
                    .iter()
                    .any(|signature| signature[..] == **digest)
            });
        signed.then_some(*version)
    }
}

/// The version code an `INTEGER`'s content writes, of 1 to 8 bytes, in
/// two's complement.
fn version_code(content: &[u8]) -> Option<i64> {
    let first = *content.first()?;
    let fill = if first & 0x80 == 0 { 0 } else { 0xff };
    let mut bytes = [fill; 8];
    let start = bytes.len().checked_sub(content.len())?;
    bytes.get_mut(start..)?.copy_from_slice(content);
    Some(i64::from_be_bytes(bytes))
}

#[cfg(test)]
mod tests;
