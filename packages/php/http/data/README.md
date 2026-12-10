# The special-use names

`special-use.txt` is what this package reads of IANA's
[registry of special-use domain names](https://www.iana.org/assignments/special-use-domain-names),
which IANA releases under CC0 1.0, with `internal` and the customary names
of a local network beside it. Its first line names the registry as IANA does,
and its date.

It is the file of `crates/lunarlight-http/data/`, whose README says where it
comes from and what its lines hold, and a test holds it to that byte for
byte. Never edit it here: take a newer registry there, and copy the file.
