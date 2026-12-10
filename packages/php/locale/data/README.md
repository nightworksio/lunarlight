# The registry and CLDR data

`canonical.txt` and `subtags.txt` are what this package uses of the
[IANA language subtag registry](https://www.iana.org/assignments/language-subtag-registry),
which IANA releases under CC0 1.0. Their first line names the registry as IANA
does, and its date.

`likely.txt`, `aliases.txt` and `names.txt` are what it uses of
[CLDR](https://cldr.unicode.org/)'s likely subtags, scripts, aliases and names of
languages, which Unicode releases under the
[Unicode License v3](https://www.unicode.org/license.txt). Their first line is
CLDR's version.

They are the files of `crates/lunarlight-locale/data/`, whose README says where
they come from and what their lines hold, and a test holds them to those byte
for byte. Never edit them here: take a newer registry or CLDR there, and copy
the files.
