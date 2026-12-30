// Android's key attestation outside Web Authentication, as the Rust crate's `AndroidAttest` checks
// it: a key an app made in an Android phone's keystore, which a chain of certificates rooted in
// Google's vouches is kept where it says and was made for the app it names.
//
// The chain is the one `KeyStore.getCertificateChain()` answers, the key's own certificate first,
// which carries the key's description, read as `android-key` reads it, its schema as Android gives
// it in "Key and ID attestation"
// (https://source.android.com/docs/security/features/keystore/attestation). It is checked as
// "Verify hardware-backed key pairs with key attestation"
// (https://developer.android.com/privacy-and-security/security-key-attestation) asks: the
// description, the only one in the chain, names the challenge, lets no other app use the key and
// says the keystore made it; the key is kept at the security level taken or above, and the secure
// hardware itself says it made the key; the secure hardware's root of trust says the phone's
// bootloader is locked and its verified boot state is `Verified`; the app it names is one taken, by
// its package and the certificates it is signed with; no certificate of the chain is on Google's
// status list, where the caller hands it over; and the chain reaches one of the roots, Google's by
// default, the dates of the key's own certificate set aside.
//
// The app is the operating system's word: Android's keystore service, not the secure hardware,
// writes it into the list the operating system enforces, so on a phone whose bootloader is unlocked,
// or whose operating system is not the one its maker signed, it can name any app. The root of trust
// is the hardware's own word on that, which is why it is asked before the app is believed. A check
// that takes keys kept in software takes the operating system's word on everything, and does not
// ask it; one told to trust an unlocked or unverified phone does not either, and then an app's key
// proves less than the app it names. What a description says of the phone's patch levels is not
// read.

import { same, utf8 } from '@nightworksio/lunarlight-shared';
import { type PublicKey, type Verify, der, x509 } from '@nightworksio/lunarlight-crypto';
import { verify as verified } from '@nightworksio/lunarlight-crypto-rustcrypto';

import {
    type Description,
    applications,
    bootedVerified,
    described,
    generatedInHardware,
    madeByKeystore,
} from './android.ts';
import { type Trust, type X5c, certificates, rooted } from './attestation.ts';
import { MOST_CONFIGURATION_BYTES } from './bounds.ts';
import { WebAuthnError, refuse } from './error.ts';
import { JsonObject } from './object.ts';
import { root } from './root.ts';
import { certificate, list, listedOnce, rootsOnce, texts } from './settings.ts';
import { StatusList } from './status.ts';
import { fromBase64url } from '@nightworksio/lunarlight-encoding';

/**
 * Google's roots of Android's key attestation, as Google publishes them at
 * https://android.googleapis.com/attestation/root, read there on 1 January 2027: the RSA root of
 * the subject `SERIALNUMBER=f92009e853b6b045`, which holds until 15 March 2042 (its DER's SHA-256
 * `cedb1cb6…800dfc`); the ECDSA root on P-384, Key Attestation CA1, which holds until 15 July 2035
 * (`6d9db4ce…4bcc0`); and the ML-DSA-87 root, PQC Key Attestation CA1, which holds from 30 October
 * 2026 until 30 October 2036 and signs the chains of post-quantum keys alone (`186b2e7e…c4ae28`).
 * Each is DER in base64 with padding, as a configuration writes a root. A chain may end in an
 * earlier certificate of the RSA root, of the same name and key, which reaches this one. A `verify`
 * that does not check ML-DSA-87 refuses a chain to the third as `unsupported_algorithm`.
 */
export const ANDROID_ATTESTATION_ROOTS: readonly string[] = [
    'MIIFHDCCAwSgAwIBAgIJAPHBcqaZ6vUdMA0GCSqGSIb3DQEBCwUAMBsxGTAXBgNVBAUTEGY5MjAwOWU4NTNiNmIwNDUwHhcNMjIwMzIwMTgwNzQ4WhcNNDIwMzE1MTgwNzQ4WjAbMRkwFwYDVQQFExBmOTIwMDllODUzYjZiMDQ1MIICIjANBgkqhkiG9w0BAQEFAAOCAg8AMIICCgKCAgEAr7bHgiuxpwHsK7Qui8xUFmOr75gvMsd/dTEDDJdSSxtf6An7xyqpRR90PL2abxM1dEqlXnf2tqw1Ne4Xwl5jlRfdnJLmN0pTy/4lj4/7tv0Sk3iiKkypnEUtR6WfMgH0QZfKHM1+di+y9TFRtv6y//0rb+T+W8a9nsNL/ggjnar86461qO0rOs2cXjp3kOG1FEJ5MVmFmBGtnrKpa73XpXyTqRxB/M0n1n/W9nGqC4FSYa04T6N5RIZGBN2z2MT5IKGbFlbC8UrW0DxW7AYImQQcHtGl/m00QLVWutHQoVJYnFPlXTcHYvASLu+RhhsbDmxMgJJ0mcDpvsC4PjvB+TxywElgS70vE0XmLD+OJtvsBslHZvPBKCOdT0MS+tgSOIfga+z1Z1g7+DVagf7quvmag8jfPioyKvxnK/EgsTUVi2ghzq8wm27ud/mIM7AY2qEORR8Go3TVB4HzWQgpZrt3i5MIlCaY504LzSRiigHCzAPlHws+W0rB5N+er5/2pJKnfBSDiCiFAVtCLOZ7gLiMm0jhO2B6tUXHI/+MRPjy02i59lINMRRev56GKtcd9qO/0kUJWdZTdA2XoS82ixPvZtXQpUpuL12ab+9EaDK8Z4RHJYYfCT3Q5vNAXaiWQ+8PTWm2QgBR/bkwSWc+NpUFgNPN9PvQi8WEg5UmAGMCAwEAAaNjMGEwHQYDVR0OBBYEFDZh4QB8iAUJUYtEbEf/GkzJ6k8SMB8GA1UdIwQYMBaAFDZh4QB8iAUJUYtEbEf/GkzJ6k8SMA8GA1UdEwEB/wQFMAMBAf8wDgYDVR0PAQH/BAQDAgIEMA0GCSqGSIb3DQEBCwUAA4ICAQB8cMqTllHc8U+qCrOlg3H7174lmaCsbo/bJ0C17JEgMLb4kvrqsXZs01U3mB/qABg/1t5Pd5AORHARs1hhqGICW/nKMav574f9rZN4PC2ZlufGXb7sIdJpGiO9ctRhiLuYuly10JccUZGEHpHSYM2GtkgYbZba6lsCPYAAP83cyDV+1aOkTf1RCp/lM0PKvmxYN10RYsK631jrleGdcdkxoSK//mSQbgcWnmAEZrzHoF1/0gso1HZgIn0YLzVhLSA/iXCX4QT2h3J5z3znluKG1nv8NQdxei2DIIhASWfu804CA96cQKTTlaae2fweqXjdN1/v2nqOhngNyz1361mFmr4XmaKH/ItTwOe72NI9ZcwS1lVaCvsIkTDCEXdm9rCNPAY10iTunIHFXRh+7KPzlHGewCq/8TOohBRn0/NNfh7uRslOSZ/xKbN9tMBtw37Z8d2vvnXq/YWdsm1+JLVwn6yYD/yacNJBlwpddla8eaVMjsF6nBnIgQOf9zKSe06nSTqvgwUHosgOECZJZ1EuzbH4yswbt02tKtKEFhx+v+OTge/06V+jGsqTWLsfrOCNLuA8H++z+pUENmpqnnHovaI47gC+TNpkgYGkkBT6B/m/U01BuOBBTzhIlMEZq9qkDWuM2cA5kW5V3FJUcfHnw1IdYIg2Wxg7yHcQZemFQg==',
    'MIICIjCCAaigAwIBAgIRAISp0Cl7DrWK5/8OgN52BgUwCgYIKoZIzj0EAwMwUjEcMBoGA1UEAwwTS2V5IEF0dGVzdGF0aW9uIENBMTEQMA4GA1UECwwHQW5kcm9pZDETMBEGA1UECgwKR29vZ2xlIExMQzELMAkGA1UEBhMCVVMwHhcNMjUwNzE3MjIzMjE4WhcNMzUwNzE1MjIzMjE4WjBSMRwwGgYDVQQDDBNLZXkgQXR0ZXN0YXRpb24gQ0ExMRAwDgYDVQQLDAdBbmRyb2lkMRMwEQYDVQQKDApHb29nbGUgTExDMQswCQYDVQQGEwJVUzB2MBAGByqGSM49AgEGBSuBBAAiA2IABCPaI3FO3z5bBQo8cuiEas4HjqCtG/mLFfRT0MsIssPBEEU5Cfbt6sH5yOAxqEi5QagpU1yX4HwnGb7OtBYpDTB57uH5Eczm34A5FNijV3s0/f0UPl7zbJcTx6xwqMIRq6NCMEAwDwYDVR0TAQH/BAUwAwEB/zAOBgNVHQ8BAf8EBAMCAQYwHQYDVR0OBBYEFFIyuyz7RkOb3NaBqQ5lZuA0QepAMAoGCCqGSM49BAMDA2gAMGUCMETfjPO/HwqReR2CS7p0ZWoD/LHs6hDi422opifHEUaYLxwGlT9SLdjkVpz0UUOR5wIxAIoGyxGKRHVTpqpGRFiJtQEOOTp/+s1GcxeYuR2zh/80lQyu9vAFCj6E4AXc+osmRg==',
    'MIIdmzCCC3KgAwIBAgIUa1PvuLzDHNz+BSeOeeECKB85SHswCwYJYIZIAWUDBAMTMFYxCzAJBgNVBAYTAlVTMRMwEQYDVQQKDApHb29nbGUgTExDMRAwDgYDVQQLDAdBbmRyb2lkMSAwHgYDVQQDDBdQUUMgS2V5IEF0dGVzdGF0aW9uIENBMTAeFw0yNjEwMzAxOTI1MjJaFw0zNjEwMzAxOTI1MjJaMFYxCzAJBgNVBAYTAlVTMRMwEQYDVQQKDApHb29nbGUgTExDMRAwDgYDVQQLDAdBbmRyb2lkMSAwHgYDVQQDDBdQUUMgS2V5IEF0dGVzdGF0aW9uIENBMTCCCjIwCwYJYIZIAWUDBAMTA4IKIQCdYO7IQCGdrGM1ks6O1JUAgo+m4+/Ab0AWZTf6dAcv6WMt62ZcLscp+pVSl8usqvUZoZ58weWHmoQb8+n71/7bL8olJFaRnBIV+KPLN7l8eOPIp46hrylhyTLUX4OITBlylM3Fdb1GfIHmZojvUMIqCW2I5eeYWtUXCcc6hzuzJvPs5ukHPG4Nkk0KeeAcoKwRZyp2Q1756Du0l82tWhXHrnlUBnY/l5oRi97YKpymYJqAvOqTYszFULhoKq7WQaxJZWMQAVFUe2blTPuu4+9X+eQJGULclr/I3ydw2MQzKx1EnvvrUIo0oOmmE6oHlX2HDs9TVDwky23qj+80/VL4CVGgC2kgQ2+QxyntF42JwK9WD18dmb6IOPKgkg7kb328Dn4WmO1h/WJjmgTHQ/xPUP0EeCqhndxeLKkuQ2cIgHnI5qrflurvXm5YNAWndUzv0bzX4IpkDOkwOlsSpkow+vqpSsd+Wb1wGRer4WSqHtK/JBpKKxW0cV4b7moyjwd/RNeoF7oGFBETTo2KVA7vpJ5gjryfHGVoZGcQBlf0JqQujmTKfXsDj90L5tjPAhdLZHH5RX/Epi3jIKq/+tbL8eaerbfHYbyMr9yY1/yvWrwsRN2xtbYDbk58ENS6AaT7dvkPGHpy6rEwLU5Dq1RFSuegZ5gRbML45grwfdZW4H2MnxCmvUTS7YvQzosw0GnJYfJkOAAeVvwD1OGb4aq/QlGuzsaTAXOv0G7Cx4xZnIyE/wN8WpcRnqK0ai/I9Ppp1BaZqE99344Ji/X7bTGigmhuWYFWgc8kV6KRGYnKZLSukaDj8KhEYT8Ry4XFDBrNFptWgxAx84yI9BIu1BD1ImP8mmEXsJkOW8lyf244aQLdf988XuXz2HSSJGBuwq3ZWhctmI8qkoVpgyP3bG/Fj/eQOSbzBpn517ni4ggUt5pDx+r+I1UU5pzOxBjaVLkq+rMGUfxTRrUoA/zpKwI/S+jXcIohZw47WaQM4+yJKoAgYcbStlWoJcOGqcmSaTKER04UyinpnottPKma5iPa5GL+uGBsPJemHFL7udGulJ8Iv1q+SNSGUt94U23Ja8/zHTQQarlg/gbjvtf72yEH8Rep90QwIgr2mdQLisWVoOcoTmDgjvIhgRfpIPFMCZHw/SY3LrH1U09Xw9UIlDEaEohyEE1Le9Pfmeggif6eOUx5YDsk26Cam3/ESSfkwFtFCsQi8BvA5FgPXegDhkHxzisjuugzz0PPnDog9YD2U2qNw/h+/lgUwWjPl8rk3WZV9baULSTjOG3zboxUGECfvqdCa6maXN0Q8GlyA0oaT9SBMIxqccJQ01jP74Ce8egYZLZ9EpEaTmcjP1wIXc469ygipFlgzm/pxZZng/IZC6VcDbqHgPeb3Hsznhv9T7+DwQhXHQI2IpkBonG6+q1wYW6ZnFTKItvq58HXiekcbTVE6JwCbIpJHFoPvQhRzB+q9FEZwrTxyHVIbFWD75PidN5AGT+/2t0kELgk6nfgopHdH3kiLGTun3emxG0o11yrPjfhZroI9BouFZFzbgxfz9YiCmCSYUKR4yMYTXRBzjI6n7qYvHxzZOZS2bLQ2mJfApLjvJDe2o+Ax4tjAg+LGsmEQZvbP9+kA58rpFZN49GyL2F4zaicPCuCjpA1sIPwU9CdNjI1QlgzW8p8kl8Zb/k8rfi6hk5UnFCociea53J9HBfngH+40aTR35sCDPD1Pto5E2OHYshaANBaNIONhYoWAmyTcbeno/3LQZUMj5hudFxMfJNcMzUlBtBOKDssunnlx6GFP6OB3Qa12/RihCvTmGlQjtH+kYfVu10ZZbv2vDjqq7cRYuzzNgrh9p8GHENlGwZjHCh8DbHoNcOYvy2EvJakna9ZdGAooIq1Tk2WPvty4UiEdM81kwGxbt8qYQ/OuZK5jcvwg+AOgvLl/jWcGRqmPUJmvEqqkvKzv3deh7GDVnjPSzs4DEtVtnFmE4mF1rCRSjdbdjB/IyTE26Mr0VCD1Gg6isM7P2+u/ZJJ8qVuMgMP+7CurO0EJBh8NU7vs5P5uy2WVeYssXt+cJx97dD53Q2bP8jrpB/AiP9pPZT6hS4CySmhyinSheo2xraA104dw4XKlGEAisO9hFgodjxXJPYac/QxqXojWcHzIzfEW24YbeVJxhE5c/BddYPfed14eFBk/G+jOApap6ITYuLDYIh4OrCgQijrjuHz48CN+cTv7tmJkjlY9CMI4LdE+Oqm5C+GqA9u5fpvYZtu87ieGRtv7Yepp2kiB3zI1k0jT8KL+rV6fECf86uF20mZYwa6IfrtP/qMAAIkFtKNHqbq1/k/48UvhzVQ3QTmDOMh4cmns+tVTh97I8jRD9nztD9Mekoo3U8EaaJVu8/+JGwh6QbynmHxXER21IKevXQI7GyS6HglQRveo5aMZmM9G9z1Yejdq00C/49f3JP1t5wEO4ng4c+FpvJtO3+RaiGGdAvHbpwtstUqe0kRSVkw0lguS1zqepmmZzinr58i1AMkJ8lrLb2A3xWadXxDfu7uAGDrwHS0DUOSpkjWiqIneqxxN1dmRdnmHY+BNuIg+iI1lZ/C6MktMMByTKSFPL8x81dXfO2qchQwqYtcpXlKoO7AceG8HtLiEuGdBg1v7uJlAZZG/bFEyFwpVyPyAKAB131FF+G+DI62czl3Xe6HRPLO8dSPTy4rj2Y5wxDQdBeKC7agGEnTC96H2CnsURrNNIFHt+/j3uNJaH5IK5vNwOpHpk34tokWjJYy9vom5Bj1eYS5AJL4JVZMla0iWa3dcvas7DV8q1QQORdBqUx8AoXbP9+oIb/0AQbAGOeC/bAJ2KnWkyCxxHqOPxNE29OoXMUg9klVkXHZ5M2zy7XhaewJQTCHcouwi227ZngPJwhm1C4xjo9rDp2xky0LKXlJIYJ7n3t1J+TVW0KTKhhNHmx5cDVcMPz+gQHZI//J0E4hNs/dJfmh6F1ug96x29YBruEL6+rGEcRqFajak/HWmk1G1ZAMokpQnO3p9srfRjmVdTNZwpUygoEnoWeQ6p5tWkHxJBHCLRcJQDkF0zOn97VtaAhTTFCG1w0111E26R4XbHmEPBbuNi6Oe3Ak2KRwRDkivZg5sYAlA8Ov+AFot6L+sslBaLXHNGxgwBH50cpmxPvJYuNfO1TAHZu3l54mglvdM1iyHdb64yDR0kNhMWGWFeMuWKydnjV6Qvd+ZWnPN/PPLCclQujhnWT6Vn0INrNSaPP9zv2n36T0RByDMDuWEFcaaCcurfbnjFLHqbPs9iYpwP1Ky+/GGqmFQPczhhgJEUfxfXnbIf1ZqsqxSZOWDjvp8nBBRPxdasMQFEFPd2pT3arsawVSzcL5NO5Mn2EeZ94z6zW/8kF50rAo9pKuWuqO2POIJdoiQlnzg4m9Gbw9WwXtgCvboT5ngl+7Q7nNXGD/PPRGbz2jQjBAMA8GA1UdEwEB/wQFMAMBAf8wDgYDVR0PAQH/BAQDAgEGMB0GA1UdDgQWBBSWjGo3Dos5kYg1FXiuoBzoxohl3DALBglghkgBZQMEAxMDghIUAMGJCM8bdlfpZIod5wYkZ/70Zmj34Tg4gJUvjpRYodNGXG1v1ra2tJlQ+7+08BZtSjQ73h+5SharhL5jI/0TVZN2sHsmvfl8CcERzOvrb/Uz759Yh9hxM8iiboZ2zxBzjx1BKkKLMY7qt3h97uEh7E2uHY19abBhORBSBo6uLM8Nad4tZveO1M8koR7BSE7H0NIlSXNLEQiv2xSQfbSFin7IQf1bUwJULuET9371NYjmfQGNG9yhTlY5X5+MDt8b0KeUjiTPZz0OeXW0AdZfmBx8dgSxU4TYM2RaSHGPU4Mz40tLP8uUQLE6HBRicJJrL7syOdrDG9ZVU+OzUBo7iX0qzqsiqrBE7seNVYvMt3XUQ2yX4/rXpbg8ln5n+mHjRdDoTgvYp13SHEKbGIchpvwb75xtQguPCZ9DEKd3ovlFYysIqQWj6ee3BJwQe/92oPoMQmCxDNEB5kL48qLOru6ezVS+KGUblIrE9+8Xi+CVRZMcf1vF6tXInx1PzN9mdW8WbRl7GZBVsw0qP+/9fjVsaV3Hm2xOlMvAwITOH4wDmQK2nhufjHByzQ+/vjTAKpc4kFIko2umkO4W6QKn2cNqshXSUG2iMApYMDV8RN1X0CxcDbA2OtE/3j5tZLVkmlqKkawfC0zE09PsUDiz36r/+drPzJTNC9FE2gVA/qD/C1E1TeU3GYONs9gREIWQh6F9dNr8CEKuzFqjUFlQFQHDToEQAbN3nkKbH17haQ0dXgtw12W1N5LF1wvgKAvnsA65aeNXG32fQHbKq3NL7Siozd6ZsyNwwohicmC1Ds7SUrabQmjFCZg2EjoUz+iTlcUu4tqaEUbsHQviN6pMtDINOgdXclJml3yVBjZp7+Rk6nyemXMpw8NnUXMiQHt1q2y8pNr1fpo5f/EUfnlqFfhr+FRuoKcksPX4E2O3HzEO7FKmJdfog0PkeJ2Jiu/rWhISfYFXJlwZKgmipYxC6d/lqwPUuiSOxfQ/iJebUBcXYg0awkWvOwrd0Xt1WtofCGQ9acmKrFWYMI1o1aE6huJd7/tgSHc0mGlWEP9Qm9ZqzkeeMAoclAjCKjP784tcvL0ZDyKCKNK5r/6JFhmyG4duX1wdv+3Enaw1IEFfzngEawasRzLdBSV2FnFDA5QBOwj6559hZozZD81OLwWceYu66wcl/ktbNmDRaOMomujq0hr+vwvdVFTTBmgqbfrCJicXQygMigj7o0nFDVOnN1U24IJ9kPfo76Os38g2jp5VuGmC3Y8UzLNzm9+7OrqF3xXZvYtvYNaf8jeMH6UKtj2g9CxJj4FbSutepy0aT4/DclUDNsv5otli14nsu3EW6EgxyA/6nr8ZJ4GiCdj94+UZpJpi3+Wk8sLUZbB0eg6yO2fLrQo2uecj4hbFEaa7ds4bMAWuqaCJ3UUyPwFDVN9DdM52IvyVQXvnXgy/Z13gJLLFd6DW2d/P2xvUecppa/PIT9xLHbhYw1Lq8bIRhIyVxlTDIxEXZ7Ugs3bMh9BY1AjuUikvZA9+u65mDeeQleI58uYOxGuMTfnz1wZeYJ4yHTcUMs+A3rq+SKZ514ysK3SmzcLcs6M3ExSGveGnIHY5S86kfBSnbstSS2T/VizWEMPVn+4z2+M0Ywot9nY33y9JkVeHW0T6Ns5uZB9e4040FqCiZxjp6XqOXWTzOwA9uFoboFbO7XYadMWERuD38YUmPsRlW3ds0xuMH8k1VKN5ixSUp7Vgrn8AiGkuqrGG3mMLr6MdYeW/JavD5PyySDPHfIjjAo3yOpfxS8qztj3OwYLgm385qx75d276AbxAxfNMADamdVCHJUp+hLQVFK0PK4VoCN/3xwuuGLBG5kdjCzBn9PactGYfk13X6yaqArKF7Cxe8MW+oV7BW6+KWa9pcwGQjcM5QxqgY6wh5Wh1Wj8YAZL2fgaE4ODMIswbInkLsaQquRelAuz3H1IS5tJYbCyi3+d75gFy0QEMIxsc2+wvOaC3Xwto78soFvAfGFSke+sGQtDKraFeqJZayID9+q9TNzEv6/uVr2vR8hCagAYHY9ThEabizsLgggUa4dkwMjJGRhD+SC2bMJzf7lzdEXdTlxnzxOgDPJlKZ5Hv8XElmv/maw93AHefC8NMyH9myx9bHbAKnqkUdYui1ORNQymNDJLOWX4VysjVVSrLpcKzciGj2M7ZATKDv5M+E1oVH2UFZslsVwBY5CYPsyagEgqxp9oICD71073xl7c4tFXD4v48JpaJP9qQs9RXjyxYIxQN7yZB3rSH1bfd065jgMB92b1vHo6igtE8+WmFCiwT+EGvW8FcUehks3T/im2Dp+rBCLn4XU/yWQ1ETmNFiHyZNVz/0qIdcjusk/XNopbw9xgeWXmEbIBBZ8sPgp20J83Soszm7VOdHf8z247kR+zAyGaFOHPu0ISn/sNq1F4S7iRZBZaMUhWwH1qCQdWmFF5/WxSsqFkyYuCOK3AogXc5tkaYI3P/U1J6h6LOkGkr3UVrd7XehmV/SGWmXTKskYqGQFmdG1/HYLB2ulaaJDUVHxxp37ciroKix90DSaHgX3C2t8biTwSmCG7Grvurn8NZyAoR1tOOdiGRTsJ86EbHv37t/gBAjdH6ZV+D++jq780t4FYU/+C5phsDX6iWwNPvR6daSeq9NTPBmJiUvT/xTvGz7/naTLQP6QGu8KOxfmLHb402zayn9xyTSsZ8aAxwv4ySZyzMPsUzeXZCkaPQDp0AocVt/NxcBmWRNExd/I+u9SqhmFZIshTetA4efy/Hr8ghQf9IoTZoOWKrvuhLhAyZM26fb09OnR9vQwHuCW3zYeNNFMztTPL8btEhTR3EwV0xQ46+P/CcqxWnZrnzTHp+HjRwmn5ubNbqptVR2nlB7yYBC21w1L9y3RST8RVY4bTQho7zPVY3P2Vg9+QMMDU6ewc9VXdxYg1JW3zBWgRrnzOmPxez+s/pag2+e9BVd123wFnXN20uIuhAJPjIwN3UxTcXXYLV2P7mSmciC3aAG5CdhP4jdOvUv3ugcVrbTJ1QK8QdZbghw7+0wcEETqR1TI+Ze+xghG11bukyc3CzWrcoerVARpZZzUjHWJzJn6AgNuO9uUM5t4U8lpQBhwLPrBRl6IoPvSUoGXBPUqPAMOrmU3WGymCRotY3H9QRCe7CFr4wUCUUcuooVBaVF9p4HTzGMZ6zB3f6MVgWkJ1VpaNQpPleqZMBn94zfdP6bUlmAMrLoAiNtgOpe0NveP52BwypcizdEap9Wpkw16ruA6B8gHzZWfThMB/1Tu81to4N5T3zdL0fBLxuL/pKoYSgQ9eWmol3GtcBGR6O93dkIs1MIzoA4P4JlnXaliMKgBnHe24Wzla90rh4aXRy3yjEH3TNrl0jaSh5b0bId4w0B4XiqbBox/z25lrpDT9V2hhwX9Vhch7AH6Sj43dlIUdWj9Mbb9/ayFgUTmNgZE5K4UXRmUbnJBbvLCdBJ3tJrHWL8EYtQCW2cwJQKwFtzTk/REERrtHSCUc6AwaEv+9AQ1dcl8E1mn7YW5Sl9XvhanUIXhvoJ8W3sVcoXjzJTFAIT4cLSg0hxF293dqDEB0qJZH1BqA4u/l+jzxbjYUDU0t5IfcVF8V3vzAvsIKEWUbIqCJTBVCSEQTjGzxZDNZG13WdjCD9gWxGTLhMQtTKn7oxrMxZfYlO9OhEVDZnAMiEbDLOOBiZV12tai20YxvKBR/SbpifnTMHXA1k+TGwOkf9YBXxUvnZWzhN68dHDIYpDKdtITl055ArhG+sZBO0xvxGZSRRj+8v1NMTiuq2QidHxe0AT+6dnLIRjZRKmZHP9SVnnwguk7EK9e4btYav3oA/MODPVXUm5tuUH+OpLYqXanjFmbZvFALQf7nNrDMv3zfN1jGevEc+juyxDZK+8X5oe2myPwMab3tJyMPxemzY3w1BjdZRkVYh+pYC2RumLy5EtSpKEFVK28/w1bc3jzTayONasasePrEkTx4V6Op9JQ+tVHfF2MvqHuag4fOzO1GJykeYB9ou4gEEWWXXLTO6e9NRSNVUSRPsh5RaYC9JaGiJv7cew4Crpjfy0qmCI8uVVow1hm4+rs+BAJIUAs2w8z9sYb9fGnREh+Ue3rLPowTRYh+2Aa/mQ37z1QYEU99xnK479mEd7HglPapz+s8dnj1h7tVCQ5W9/ia1dSLQ3G7UXE0iM1ZDx8Fat03SXD1zhCiw85Ku+5H1O3mLLCRaCtlx04mTxF4uOtUzd9LuFXF5Nik6v/pZPuakgSptRgGwJISaISDZDod3M6eQDEpa8VgDYUzcudth9TTwe8Q8Ep2Jrud1DwAlupfA+cL207X8RLCK3S10luMU36Te+7pId0SVeAcH79KWBiHtWKu7nxiJZDllRoJSK1LzDEU7pvG2hngsjS3M5it0a/k/wur8h7mhnPvt7o6Deujh1wyrUbtk7C63ZiCMNBC2EWN7NO9mY8Qi9tM1IbiT2TyAgFX6SKEIsUfsYWWbqhna4KL586Brd2JzYz0/95ynjTjF7VRTcPpTevcsmxsOkinkd2EF9y34X2lF5PkPyHmUvTNbwVKfmza7Pn1ESu/jyHnMv9EROkCEa8VLL5ipMZ6T5C0tmbIuIjIxbASHAK+I6Dm8zKReMJ18SkmWrJOiWW73P4uWdGUVZSxVXafcE+XG2kHsr6GOBihJxTbQXa/mspWUjcPirQo+Evy9oS2IQTDXNiNs4mP7LS/qR2EK55EJ5vGQwh/NmQUgo1jcuVCtNe8twST6Vb1nq89r3Na7BiQcjdJhf/s/RV9/Cpo5cPiRwQdRly4ijKCBpE5sK6txrVhodJgCSqI85uwBWQLHa0OAjeRi8rnk0qsp9jtR/iTg2a7WrPMQ7q8oS36esFrA+8M4kou3mPEf8d0IvE36g1OYq9d6OPQziMfqgZfA9dRSMvKjrZNbmmPZx762gOUjOu6wfR8Aac12+5Hwht2iEm2zQEcTuIW4oim0PwWll5kuwaqAbFJFDu9hWgy+uYYK4fHqEzFAuNzTEwNgldy1BhiUbzQJYToraY4LUHLflRNm0y4asNVNpgTYpfiFB4sjDZqXlwPgY73TDggRcwT1jqG5SWkke4a2bhnGAOXk5bG0FloKbkNgXNiaZeGYigr8gE8fVIb8gImVimHmLW+th8sDfpYDN6gffFevS+GOmnMdAvNCUhVTwWXyrL7EN9tkI8JnJa72L1PbCafoH6K+Y3aTd6T08gTQuymaHXfZygnG6cSVeeFyZnA34mTkl5TEmOTB5o+clw3HLCdKWWMVgdlRpbLUY/ERHTyG7SMc9sHS5j1DGRcfzOZBgFyWhk/ZcQQItd7imZV6xyi06KZswu7RZYOXbfHvr6vwgKoUk8DnQJaTs7XAylwJmpNd99g0SVdDH4cKlU4notfEqpAcM+f5m9Kn3ZO02cxr/2MdSkCB/Yn6EzXb0ya2/Wtzgb83n3o8/qmGcWm/82c+YuhKXKhXjqV8qYrKS3t38ECQhlCjGCZHUODU2tsuqY1TqeJU0SZSGqLjwVnvB3H0KkX2AJQPov2AYwwSzrEBpQR03vsiQlyNDeCVRl5DWFKFlt86vWH4RcueJzNpW2WkvcrAcF8XDSXBPZ7usSjgn5EhI4C7H8j3V3UK/EqOaBbWJNlyGRBWahUZH3thoxeZQMBVJlSoAb4xAXRWRqzRDY3Frrumig2WinikQG/575jTN/IiRkzcZbhOAjYNxr8E11f8nIF+gTik2W1m9q/WOdqf1Wjv7GJX31bqUYzKxtp3ImhWA37J6SPx+Jd3e0HXTgT45ByyP2kHiYFQu9e43ngorenwQarUKfNKjqzSuppaoMLsdK8GIblQQ1iV4KJokpGui8QVamrtAoeBpWk/7+2U9vLL5vI3Z6rSVqyqrT2mj27vJRt/3hP/GWs3HWtBYmOEseLlp4o68Z03+4AbQ+KuQEFRNBJg0jY3110eyQOV8w27szzy5VyhsH46WVhiD4/U9ZeSXVTuFJRbQopdpl1qpR/1/BDa4ZekQmO5R8189BSGkQPZnAPi+1zGCQ0nQFuAgbe7x1Bde62z5ukNIVuEhZPXAxAiOj1IUmWGi9UIHTZDaGqDmr41TG+pxhknLlOkuMrQ/f8AAAAAAAAAAAAAAAAAAAAAChEUGCMsMTs=',
];

/**
 * Where a key is kept and its attestation made, from the least to the most guarded, as a key's
 * description numbers them: in software, in the phone's trusted execution environment, or in a
 * secure chip of its own, StrongBox.
 */
export type SecurityLevel = 'software' | 'trusted_environment' | 'strong_box';

/** Every security level, from the least to the most guarded. */
export const SECURITY_LEVELS: readonly SecurityLevel[] = [
    'software',
    'trusted_environment',
    'strong_box',
];

/** An app a check takes: its package name, and the SHA-256 of each certificate it may be signed with. */
export interface AndroidApp {
    readonly package: string;
    readonly signatures: readonly Uint8Array[];
}

/** What an Android key attestation check is configured with. */
export interface AndroidAttestConfiguration {
    /** The apps taken. */
    readonly apps: readonly AndroidApp[];
    /** The least security level taken, the trusted environment by default. */
    readonly securityLevel?: SecurityLevel;
    /**
     * Whether a key from a phone whose bootloader is unlocked or that did not boot verified is
     * taken, which it is not by default. Such a phone's operating system can name any app in a key's
     * description, so a key from it does not show that the app is the one it names: set it only
     * where a key of a genuine phone, whatever app holds it, is enough.
     */
    readonly trustUnlockedOrUnverifiedDevices?: boolean;
    /** The roots a chain is checked to, Google's by default. */
    readonly roots?: readonly x509.Certificate[];
    /** Google's status list, none by default. */
    readonly statusList?: StatusList | undefined;
}

/** A key attested: the key, for the caller to keep, and what the attestation said of it. */
export interface AndroidAttested {
    /** The key, which checks what the app signs with it afterwards. */
    readonly key: PublicKey;
    /** The package name of the app it was made for, one the check takes. */
    readonly package: string;
    /** The version code of that app when the key was made. */
    readonly version: bigint;
    /** The lower of where the key is kept and where its attestation was made. */
    readonly securityLevel: SecurityLevel;
    /**
     * Whether a certificate of its chain is past its end, and was taken because Google says a
     * factory's hold past theirs. A caller that holds every chain to its dates refuses it.
     */
    readonly factoryExpired: boolean;
}

/** The members of a configuration's JSON, in the order they are read in. */
const MEMBERS: ReadonlySet<string> = new Set([
    'apps',
    'security_level',
    'trust_unlocked_or_unverified_devices',
    'roots',
    'status_list',
]);

/** The member of a configuration's JSON that trusts a phone unlocked or not booted verified. */
const TRUSTING = 'trust_unlocked_or_unverified_devices';

/** The members of an app in a configuration's JSON. */
const APP_MEMBERS: ReadonlySet<string> = new Set(['package', 'signatures']);

/** An app as the check holds it, each signature as bytes of its own. */
interface App {
    readonly package: string;
    readonly signatures: readonly Uint8Array<ArrayBuffer>[];
}

/**
 * How Android's key attestations are checked: the apps taken, the least security level taken,
 * whether a phone that is unlocked or did not boot verified is trusted, which it is not by default,
 * the roots a chain must reach, Google's by default, and Google's status list, where the caller
 * hands it over. It is built once, by {@link AndroidAttest.of} or {@link AndroidAttest.fromJson}, and a
 * configuration that could not hold is refused then.
 *
 * Its signatures are checked by `@nightworksio/lunarlight-crypto-rustcrypto`'s `verify` unless the
 * caller hands over another.
 */
export class AndroidAttest {
    readonly #apps: readonly App[];
    readonly #securityLevel: SecurityLevel;
    readonly #trusting: boolean;
    readonly #roots: readonly x509.Certificate[];
    readonly #statusList: StatusList | undefined;

    private constructor(
        apps: readonly App[],
        securityLevel: SecurityLevel,
        trusting: boolean,
        roots: readonly x509.Certificate[],
        statusList: StatusList | undefined,
    ) {
        this.#apps = apps;
        this.#securityLevel = securityLevel;
        this.#trusting = trusting;
        this.#roots = roots;
        this.#statusList = statusList;
    }

    /**
     * The check `configuration` describes, with the trusted environment or above, a phone locked and
     * booted verified alone, Google's roots and no status list where it names none. Each value is read as what it is, since a caller in
     * JavaScript may hand over any: one not of its type, or a security level not one there is, is
     * refused as `configuration`. It then throws a `WebAuthnError` of the first that does not hold:
     * `android_apps`, no app, or one whose package name is not one, with no signature, a signature
     * not of 32 bytes or one twice, or two of one package; and `roots`, roots given and none, or one
     * given twice. Every list is copied and frozen.
     */
    static of(configuration: AndroidAttestConfiguration): AndroidAttest {
        const apps = Object.freeze(list(configuration.apps).map(app));
        const securityLevel = securityLevelOf(configuration.securityLevel ?? 'trusted_environment');
        const trusting: unknown = configuration.trustUnlockedOrUnverifiedDevices ?? false;
        if (typeof trusting !== 'boolean') {
            return refuse('configuration');
        }
        const roots = Object.freeze(
            configuration.roots === undefined
                ? ANDROID_ATTESTATION_ROOTS.map(root)
                : list(configuration.roots).map(certificate),
        );
        const statusList = configuration.statusList;
        if (statusList !== undefined && !(statusList instanceof StatusList)) {
            return refuse('configuration');
        }
        const packages = apps.map((one) => one.package);
        if (apps.length === 0 || !apps.every(holds) || !listedOnce(packages, () => true)) {
            refuse('android_apps');
        }
        if (roots.length === 0 || !rootsOnce(roots)) {
            refuse('roots');
        }
        return new AndroidAttest(apps, securityLevel, trusting, roots, statusList);
    }

    /**
     * The check a configuration's JSON describes, as the Rust crate reads it: an object with `apps`,
     * a list of objects of a `package` and its `signatures`, each the SHA-256 of a certificate in
     * base64url, and, each where the default is not wanted, `security_level`, its name,
     * `trust_unlocked_or_unverified_devices`, `true` or `false`, `roots`, a list of certificates in
     * DER, each in base64 with its padding, and `status_list`, Google's status list as it serves it. It throws a `WebAuthnError` of `configuration` where the JSON is
     * longer than {@link MOST_CONFIGURATION_BYTES} or is not such an object, a member is not of its
     * type or the security level is not one there is; of `android_apps` where a signature is not 32
     * bytes in base64url; of `roots` where a root is not a certificate in base64; of `status_list`
     * where the status list is not one; and as {@link AndroidAttest.of} refuses.
     */
    static fromJson(json: string | Uint8Array): AndroidAttest {
        const members = JsonObject.read(
            typeof json === 'string' ? utf8(json) : json,
            MOST_CONFIGURATION_BYTES,
            'configuration',
        );
        if (members.names().some((name) => !MEMBERS.has(name))) {
            return members.refuse();
        }
        const apps = members
            .list('apps')
            .map((value) => appOf(JsonObject.of(value, 'configuration')));
        const level = members.value('security_level');
        const trusting = members.value(TRUSTING) === undefined ? undefined : members.flag(TRUSTING);
        const written = members.value('roots');
        const listed = members.value('status_list');
        return AndroidAttest.of({
            apps,
            ...(level === undefined ? {} : { securityLevel: securityLevelOf(level) }),
            ...(trusting === undefined ? {} : { trustUnlockedOrUnverifiedDevices: trusting }),
            ...(written === undefined ? {} : { roots: texts(written).map(root) }),
            ...(listed === undefined ? {} : { statusList: StatusList.of(listed) }),
        });
    }

    /** The apps it takes. */
    apps(): readonly AndroidApp[] {
        return this.#apps;
    }

    /** The least security level it takes. */
    securityLevel(): SecurityLevel {
        return this.#securityLevel;
    }

    /** Whether it trusts a phone whose bootloader is unlocked or that did not boot verified. */
    trustsUnlockedOrUnverifiedDevices(): boolean {
        return this.#trusting;
    }

    /** The roots a chain is checked to. */
    roots(): readonly x509.Certificate[] {
        return this.#roots;
    }

    /** Google's status list, where it was given one. */
    statusList(): StatusList | undefined {
        return this.#statusList;
    }

    /**
     * Checks `chain`, the certificates' DER the keystore answered for a key made with `challenge`,
     * the key's own first, at `now`, and answers the key and what was said of it. It is refused by
     * the first check it fails, in this order: the chain holds 1 to `MOST_CHAIN` certificates
     * (`chain`), each read (`certificate`); the first alone carries a description, which names the
     * app once at the most, names `challenge`, lets no other app use the key and says the keystore made
     * it (`key_description`); the key is kept at the security level taken or above
     * (`security_level`); above software, unless the check trusts an unlocked or unverified phone,
     * the secure hardware says the phone's bootloader is locked and it booted verified
     * (`root_of_trust`); the app is one taken (`android_app`); no certificate is on the status list
     * (`revoked`); and the chain reaches a root (`chain`, `no_root`). It rejects with a
     * `WebAuthnError` of that check.
     *
     * A phone launched before 2021 holds a key put into it in the factory, whose certificates end and
     * cannot be replaced, and Google has verifiers trust one still. So a chain past its end is taken
     * where it reaches a root of the subject `SERIALNUMBER=f92009e853b6b045` by a factory's
     * certificates and the check was given the status list, which did not name it; `factoryExpired`
     * says so.
     */
    async attest(
        chain: readonly Uint8Array[],
        challenge: Uint8Array,
        now: Date,
        verify: Verify = verified,
    ): Promise<AndroidAttested> {
        const [first, ...rest] = chain;
        if (first === undefined) {
            throw new WebAuthnError('chain', new x509.ChainError('empty'));
        }
        if (chain.length > x509.MOST_CHAIN) {
            throw new WebAuthnError('chain', new x509.ChainError('too_long'));
        }
        const x5c: X5c = {
            own: Uint8Array.from(first),
            above: rest.map((certificate) => Uint8Array.from(certificate)),
        };
        const [own, certified] = certificates(x5c);
        const description = described(certified) ?? refuse('key_description');
        const application = namedBy(description);
        if (
            !same(description.challenge, challenge) ||
            description.software.allApplications ||
            description.hardware.allApplications ||
            !madeByKeystore(description)
        ) {
            return refuse('key_description');
        }
        const level = numbered(Math.min(description.attested, description.kept));
        const guarded = this.#securityLevel === 'software' || generatedInHardware(description);
        if (rank(level) < rank(this.#securityLevel) || !guarded) {
            return refuse('security_level');
        }
        const vouched =
            this.#securityLevel === 'software' || this.#trusting || bootedVerified(description);
        if (!vouched) {
            return refuse('root_of_trust');
        }
        const [taken] =
            application === undefined
                ? []
                : this.#apps.flatMap((app) => {
                      const version = versionOf(application, app);
                      return version === undefined ? [] : [[app, version] as const];
                  });
        if (taken === undefined) {
            return refuse('android_app');
        }
        const [app, version] = taken;
        // Every certificate of the chain is held to the list, the key's own among them: Google
        // revokes a batch's key as readily as an authority's.
        const listed = this.#statusList;
        if (listed !== undefined && certified.some((certificate) => listed.revokes(certificate))) {
            return refuse('revoked');
        }
        const trust: Trust = {
            roots: this.#roots,
            unrooted: 'refused',
            keystore: 'hardware',
            statusList: this.#statusList,
            models: undefined,
            now,
        };
        const attested = await rooted(verify, trust, certified, false);
        return {
            key: own.key(),
            package: app.package,
            version,
            securityLevel: level,
            factoryExpired: attested === 'certified_expired',
        };
    }
}

/** The level a description numbers `level`, which it reads as 0 to 2. @internal */
export function numbered(level: number): SecurityLevel {
    if (level === 0) {
        return 'software';
    }
    return level === 1 ? 'trusted_environment' : 'strong_box';
}

/** Where `level` stands among the security levels, from the least guarded. */
function rank(level: SecurityLevel): number {
    return SECURITY_LEVELS.indexOf(level);
}

/** `value` as the name of a security level. */
function securityLevelOf(value: unknown): SecurityLevel {
    return SECURITY_LEVELS.find((one) => one === value) ?? refuse('configuration');
}

/** `value` as an app, its signatures copied: a package name and a list of bytes. */
function app(value: unknown): App {
    const { package: named, signatures } = (value ?? {}) as Partial<AndroidApp>;
    if (typeof named !== 'string') {
        return refuse('configuration');
    }
    const copied = list(signatures).map((signature) =>
        signature instanceof Uint8Array ? Uint8Array.from(signature) : refuse('configuration'),
    );
    return Object.freeze({ package: named, signatures: Object.freeze(copied) });
}

/** The app a configuration's object `members` describes: a `package` and its `signatures`. */
function appOf(members: JsonObject): AndroidApp {
    if (members.names().some((name) => !APP_MEMBERS.has(name))) {
        return members.refuse();
    }
    const named = members.text('package');
    const signatures = texts(members.list('signatures')).map(
        (signature) => fromBase64url(signature) ?? refuse('android_apps'),
    );
    if (signatures.some((signature) => signature.length !== 32)) {
        return refuse('android_apps');
    }
    return { package: named, signatures };
}

/**
 * Whether `app` is written as an app is: a package name of two parts or more between dots, each a
 * letter then letters, digits and `_`, and one signature or more, each of 32 bytes, each once.
 */
function holds(app: App): boolean {
    const { signatures } = app;
    const parts = app.package.split('.');
    return (
        parts.length >= 2 &&
        parts.every((part) => /^[A-Za-z]\w*$/u.test(part)) &&
        signatures.length > 0 &&
        signatures.every((signature) => signature.length === 32) &&
        signatures.every(
            (signature, at) => !signatures.slice(0, at).some((other) => same(other, signature)),
        )
    );
}

/**
 * The app a key's description names, its `AttestationApplicationId`: the packages that share the
 * app's user, each with its version code, and the SHA-256 of each certificate they are signed with.
 * @internal
 */
export interface Application {
    readonly packages: readonly (readonly [Uint8Array<ArrayBuffer>, bigint])[];
    readonly digests: readonly Uint8Array<ArrayBuffer>[];
}

/**
 * The app `description` names, where it names one: refused as `key_description` where it names one
 * twice, or not as an app is written. @internal
 */
export function namedBy(description: Description): Application | undefined {
    const [field, ...more] = applications(description);
    if (more.length > 0) {
        return refuse('key_description');
    }
    return field === undefined ? undefined : (readApplication(field) ?? refuse('key_description'));
}

/**
 * The app `field`, a field's content, names: an `OCTET STRING` holding a `SEQUENCE` of a `SET` of
 * packages, each a `SEQUENCE` of its name, an `OCTET STRING`, and its version, an `INTEGER`, and a
 * `SET` of digests, each an `OCTET STRING`, and nothing else. @internal
 */
export function readApplication(field: Uint8Array<ArrayBuffer>): Application | undefined {
    const fields = new der.Reader(der.whole(der.whole(field, der.OCTET_STRING), der.SEQUENCE));
    const infos = fields.element(der.SET);
    // Where the packages are not a set, the reader is left before them, and the digests are none.
    const signed = fields.element(der.SET);
    if (signed === undefined || !fields.empty()) {
        return undefined;
    }
    const packages: (readonly [Uint8Array<ArrayBuffer>, bigint])[] = [];
    const reader = new der.Reader(infos);
    while (!reader.empty()) {
        const info = new der.Reader(reader.element(der.SEQUENCE));
        const name = info.element(der.OCTET_STRING);
        const version = versionCode(info.element(der.INTEGER));
        if (name === undefined || version === undefined || !info.empty()) {
            return undefined;
        }
        packages.push([name, version]);
    }
    const digests: Uint8Array<ArrayBuffer>[] = [];
    const set = new der.Reader(signed);
    while (!set.empty()) {
        const digest = set.element(der.OCTET_STRING);
        if (digest === undefined) {
            return undefined;
        }
        digests.push(digest);
    }
    return { packages, digests };
}

/** The version code of `app`'s package, where `application` names it and names one signature or more, each among `app`'s. */
function versionOf(application: Application, app: AndroidApp): bigint | undefined {
    const name = utf8(app.package);
    const found = application.packages.find(([named]) => same(named, name));
    const signed =
        application.digests.length > 0 &&
        application.digests.every((digest) =>
            app.signatures.some((signature) => same(signature, digest)),
        );
    return found !== undefined && signed ? found[1] : undefined;
}

/** The version code an `INTEGER`'s content writes, of 1 to 8 bytes, in two's complement. @internal */
export function versionCode(content: Uint8Array | undefined): bigint | undefined {
    const [first] = content ?? [];
    if (content === undefined || first === undefined || content.length > 8) {
        return undefined;
    }
    const value = content.reduce((sum, byte) => (sum << 8n) | BigInt(byte), 0n);
    return (first & 0x80) === 0 ? value : value - (1n << BigInt(content.length * 8));
}
