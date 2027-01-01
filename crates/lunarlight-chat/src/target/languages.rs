//! The languages a Mastodon server knows a status to be in.

/// The code of every language Mastodon lists, in the order of their bytes:
/// its `SUPPORTED_LOCALES`, in `app/helpers/languages_helper.rb` of
/// <https://github.com/mastodon/mastodon> at v5.0.4. A code is of ISO 639,
/// and a few name a region or a script after it, such as `zh-TW`.
///
/// Its server takes a code as it is written here, and passes over any other
/// without a word: it then reads what stands before a `-` or a `_`, or puts
/// the account's own language on the status.
pub const MASTODON_LANGUAGES: [&str; 214] = [
    "aa", "ab", "ae", "af", "ak", "am", "an", "ar", "as", "ast", "av", "ay", "az", "ba", "be",
    "bg", "bh", "bi", "bm", "bn", "bo", "br", "bs", "ca", "ce", "ch", "chr", "ckb", "cnr", "co",
    "cr", "cs", "csb", "cu", "cv", "cy", "da", "de", "dv", "dz", "ee", "el", "en", "eo", "es",
    "et", "eu", "fa", "ff", "fi", "fj", "fo", "fr", "fy", "ga", "gd", "gl", "gsw", "gu", "gv",
    "ha", "he", "hi", "ho", "hr", "ht", "hu", "hy", "hz", "ia", "id", "ie", "ig", "ii", "ik", "io",
    "is", "it", "iu", "ja", "jbo", "jv", "ka", "kab", "kg", "ki", "kj", "kk", "kl", "km", "kn",
    "ko", "kr", "ks", "ku", "kv", "kw", "ky", "la", "lb", "ldn", "lfn", "lg", "li", "ln", "lo",
    "lt", "lu", "lv", "lzz", "mg", "mh", "mi", "mk", "ml", "mn", "mn-Mong", "moh", "mr", "ms",
    "ms-Arab", "mt", "my", "na", "nan-TW", "nb", "nd", "nds", "ne", "ng", "nl", "nn", "no", "nr",
    "nv", "ny", "oc", "oj", "om", "or", "os", "ota", "pa", "pdc", "pi", "pl", "ps", "pt", "qu",
    "rm", "rn", "ro", "ru", "rw", "sa", "sc", "sco", "sd", "se", "sg", "si", "sk", "sl", "sma",
    "smj", "sn", "so", "sq", "sr", "ss", "st", "su", "sv", "sw", "szl", "ta", "te", "tg", "th",
    "ti", "tk", "tl", "tn", "to", "tok", "tr", "ts", "tt", "tw", "ty", "ug", "uk", "ur", "uz",
    "vai", "ve", "vi", "vo", "wa", "wo", "xal", "xh", "xmf", "yi", "yo", "za", "zba", "zgh", "zh",
    "zh-CN", "zh-HK", "zh-TW", "zh-YUE", "zu",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_codes_are_in_order_and_each_is_there_once() {
        assert!(MASTODON_LANGUAGES.is_sorted_by(|one, next| one < next));
    }
}
