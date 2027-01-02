# Notice

Lunarlight\
Copyright 2026 NightWorksIO

Lunarlight is under the [MIT licence](LICENSE-MIT) or the
[Apache License 2.0](LICENSE-APACHE), as you choose. It holds work of
others, each under its own licence.

## In what is packaged

- **WHATWG HTML Living Standard**, Copyright © WHATWG (Apple, Google, Mozilla,
  Microsoft), <https://html.spec.whatwg.org/>: the named character references
  and the quirks-mode document type identifiers, in
  `crates/lunarlight-xml/src/html/` and `packages/ts/xml/src/`. They are
  under the
  [Creative Commons Attribution 4.0 International licence](https://creativecommons.org/licenses/by/4.0/),
  which gives no warranty. We changed their form alone: each name is written
  once and without its `;`, as code, and those that may stand without one are
  listed apart.
- **The Unicode Character Database** and **UTS #46's mapping table**, Copyright
  © 1991-2026 Unicode, Inc., <https://www.unicode.org/ucd/>: the tables in
  `crates/lunarlight-unicode/data/` and their copies in the packages of other
  languages, under the [Unicode License V3](#unicode-license-v3).
- **Unicode CLDR**, Copyright © Unicode, Inc., <https://cldr.unicode.org/>: the
  plural rules in `crates/lunarlight-messageformat/data/`, the likely subtags,
  aliases and names in `crates/lunarlight-locale/data/`, and their copies in the
  packages of other languages, under the
  [Unicode License V3](#unicode-license-v3).
- **Laravel's plural rules**, Copyright (c) Taylor Otwell, which are derived
  from the Zend Framework's, Copyright (c) 2005-2010 Zend Technologies USA Inc.:
  `crates/lunarlight-messageformat/data/laravel.txt` and its copies, under
  [the MIT licence and the new BSD licence](#laravels-plural-rules).
  <https://github.com/laravel/framework>
- **IANA's registries** of language subtags, of special-use domain names and of
  special-purpose addresses, in the `data/` directories of
  `crates/lunarlight-locale`, `crates/lunarlight-http` and
  `crates/lunarlight-ip`. IANA releases them under
  [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/).
- **saphyr-parser** 0.4.1, Copyright (c) 2015 Chen Yuheng and Copyright
  (c) 2023 Ethiraric, under the MIT licence: the scanner and the parser of
  `packages/ts/yaml/` are written after its own, with the licence beside
  them. <https://github.com/saphyr-rs/saphyr>

## In the tests and the documents

Nothing here is built into a package. The licence of each is beside it, but
for the first and the last two, which name theirs in their own text.

- **Contributor Covenant 3.0**, under
  [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/): our
  `CODE_OF_CONDUCT.md` is made from it.
  <https://www.contributor-covenant.org/version/3/0/>
- **The MessageFormat working group's test suite**, Copyright © Unicode, Inc.,
  under the Unicode License V3: `vectors/messageformat/conformance/`.
- **Unicode's tests of UTS #46 and of its normalization forms**, Copyright ©
  Unicode, Inc., under the Unicode License V3: the cases in
  `vectors/idna/unicode/`, with the licence beside them.
- **The CommonMark specification**, Copyright (C) 2014-16 John MacFarlane, and
  **GitHub Flavored Markdown's**, which is made from it: the examples in
  `vectors/markdown/html/render/spec/` and `gfm-spec/` beside it, under
  [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). What is made
  of them is passed on under that licence and no other.
  <https://spec.commonmark.org/> <https://github.github.com/gfm/>
- **web-platform-tests**, Copyright © web-platform-tests contributors, under the
  3-Clause BSD licence: the cases in `vectors/url/wpt/`.
  <https://github.com/web-platform-tests/wpt>
- **py_webauthn**, Copyright (c) 2017-2021 Duo Security, Inc., under the
  3-Clause BSD licence: the samples in
  `vectors/webauthn/registration/real/py_webauthn/`.
  <https://github.com/duo-labs/py_webauthn>
- **SimpleWebAuthn**, Copyright (c) 2020 Matthew Miller, under the MIT licence:
  the samples in the `real/simplewebauthn/` directories of `vectors/webauthn/`.
  <https://github.com/MasterKale/SimpleWebAuthn>
- **The test vectors of Web Authentication Level 3**, Copyright (c) 2026 World
  Wide Web Consortium, under the W3C Software and Document License: the bytes in
  the `webauthn/` directories of `vectors/cbor/`.
  <https://www.w3.org/TR/webauthn-3/>
- **AWS C Auth's Signature Version 4 test suite**, Copyright Amazon.com, Inc.
  or its affiliates, under the Apache License 2.0: the cases in
  `vectors/aws/sign/suite/`, with the licence and its notice beside them.
  <https://github.com/awslabs/aws-c-auth>
- **Google's Android key attestation library**, under the Apache License
  2.0: the sample chains of its test resources in
  `vectors/webauthn/android-attest/attestation/google/`, with the licence
  beside them. <https://github.com/google/android-key-attestation>
- **W3C's test vectors of Data Integrity EdDSA Cryptosuites v1.0**,
  Copyright © 2025 World Wide Web Consortium, under the W3C Software and
  Document License: the cases in the `w3c/` directories of
  `vectors/signature/proof/`, with the licence beside them.
  <https://github.com/w3c/vc-di-eddsa>
- **The YAML test suite**, Copyright (c) 2016-2020 Ingy döt Net, under the
  MIT licence: the cases of its data release of 2022-01-17 in
  `vectors/yaml/suite/`, with the licence beside them.
  <https://github.com/yaml/yaml-test-suite>
- **The JSON Schema Test Suite**, Copyright (c) 2012 Julian Berman, under
  the MIT licence: the cases of its commit c03f61e of 2026-12-09 in
  `vectors/schema/suite/`, with the licence beside them.
  <https://github.com/json-schema-org/JSON-Schema-Test-Suite>
- **Prometheus' PromQL test suite and the cases of its parser**, Copyright
  The Prometheus Authors, under the Apache License 2.0: the cases of its
  version 3.17.0 in `vectors/promql/suite/`, with the licence and its notice
  beside them. <https://github.com/prometheus/prometheus>
- **The tests of Go's `regexp` and `regexp/syntax`**, Copyright 2009 The Go
  Authors, under the 3-Clause BSD licence: the cases of go1.25.0 in
  `vectors/re2/`, with the licence beside them. <https://github.com/golang/go>
- **Sigstore's TUF repository**, Copyright 2021 The Sigstore Authors, under
  the Apache License 2.0: the files in `crates/lunarlight-tuf/tests/fixtures/`,
  with the licence beside them. <https://github.com/sigstore/root-signing>
- **The JSON schema of SARIF 2.1.0**, Copyright © OASIS Open 2023, under the
  notice of its standard: the file in
  `crates/lunarlight-doctor/tests/fixtures/sarif/`, unchanged.
- **Examples of RFCs**, © the IETF Trust and the persons named as their authors,
  under the Revised BSD licence of the
  [Trust's Legal Provisions](https://trustee.ietf.org/license-info): the keys and
  signatures in `crates/lunarlight-crypto/fixtures/`, four of which
  `crates/lunarlight-testkit/fixtures/` holds too.
- **NIST's ACVP test vectors**, a work of the United States government and in the
  public domain: the ML-DSA cases in
  `crates/lunarlight-crypto-rustcrypto/fixtures/`.
  <https://github.com/usnistgov/ACVP-Server>

## The texts

What a package holds, it holds with these.

### Unicode License V3

```text
UNICODE LICENSE V3

COPYRIGHT AND PERMISSION NOTICE

Copyright © 1991-2026 Unicode, Inc.

NOTICE TO USER: Carefully read the following legal agreement. BY
DOWNLOADING, INSTALLING, COPYING OR OTHERWISE USING DATA FILES, AND/OR
SOFTWARE, YOU UNEQUIVOCALLY ACCEPT, AND AGREE TO BE BOUND BY, ALL OF THE
TERMS AND CONDITIONS OF THIS AGREEMENT. IF YOU DO NOT AGREE, DO NOT
DOWNLOAD, INSTALL, COPY, DISTRIBUTE OR USE THE DATA FILES OR SOFTWARE.

Permission is hereby granted, free of charge, to any person obtaining a
copy of data files and any associated documentation (the "Data Files") or
software and any associated documentation (the "Software") to deal in the
Data Files or Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, and/or sell
copies of the Data Files or Software, and to permit persons to whom the
Data Files or Software are furnished to do so, provided that either (a)
this copyright and permission notice appear with all copies of the Data
Files or Software, or (b) this copyright and permission notice appear in
associated Documentation.

THE DATA FILES AND SOFTWARE ARE PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF
THIRD PARTY RIGHTS.

IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS NOTICE
BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL DAMAGES,
OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS,
WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION,
ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THE DATA
FILES OR SOFTWARE.

Except as contained in this notice, the name of a copyright holder shall
not be used in advertising or otherwise to promote the sale, use or other
dealings in these Data Files or Software without prior written
authorization of the copyright holder.
```

### Laravel's plural rules

```text
laravel.txt is written from MessageSelector::getPluralIndex of Laravel's
illuminate/translation, which is under the MIT licence:

The MIT License (MIT)

Copyright (c) Taylor Otwell

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.

Laravel says of those rules that they are derived from code of the Zend
Framework (2010-09-25), Copyright (c) 2005-2010 Zend Technologies USA Inc.,
which is under the new BSD licence:

Copyright (c) 2005-2015, Zend Technologies USA, Inc.
All rights reserved.

Redistribution and use in source and binary forms, with or without modification,
are permitted provided that the following conditions are met:

    * Redistributions of source code must retain the above copyright notice,
      this list of conditions and the following disclaimer.

    * Redistributions in binary form must reproduce the above copyright notice,
      this list of conditions and the following disclaimer in the documentation
      and/or other materials provided with the distribution.

    * Neither the name of Zend Technologies USA, Inc. nor the names of its
      contributors may be used to endorse or promote products derived from this
      software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE FOR
ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON
ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### saphyr-parser

```text
The scanner in src/scanner.ts, src/cursor.ts, src/input.ts, src/styles.ts,
src/tags.ts and src/tokens.ts, and the parser in src/parser.ts, are written
after those of saphyr-parser 0.4.1 <https://github.com/saphyr-rs/saphyr>,
which is under the MIT licence (or the Apache License 2.0, at your choice).
Its MIT notices follow.

The MIT License (MIT)

Copyright (c) 2015 Chen Yuheng

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

The MIT License (MIT)

Copyright (c) 2023 Ethiraric

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
