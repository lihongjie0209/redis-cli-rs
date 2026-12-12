# License choice for the requested public release (review draft)

Proposed project license: **AGPL-3.0-only**, while preserving each upstream and dependency notice. This is a proposal for the user to choose; it does not yet declare a project-wide license or change Cargo metadata.

The pinned Redis CLI, command metadata, hint vectors and related adaptations come from Redis commit 666220065b7cd5073fde6d176dbd278b510c263c. Its LICENSE.txt offers RSALv2, SSPLv1 or AGPLv3. The proposal selects its AGPLv3 option for the release. Source: [pinned upstream license](https://github.com/redis/redis/blob/666220065b7cd5073fde6d176dbd278b510c263c/LICENSE.txt).

The upstream material in this directory is copied from that read-only checkout. Full license documents and initial source notice comments are retained separately, with hashes and exact origins in provenance.json. This includes Redis/Valkey dictionary notices, linenoise, hiredis, CRC16, SipHash and HDR. Existing copyright notices remain applicable; the proposal does not replace their original component terms.

If selected, prepare a root project LICENSE, consolidated third-party notices, matching Cargo metadata, and the release's source/build provenance. Binary archives must include the applicable notices. Cargo dependency, Rust runtime and native OpenSSL/toolchain notices still need to be assembled for the actual platform artifacts; these draft upstream notices are not a completed binary-license inventory.

The alternative is to defer the license choice and keep public publication pending while evaluating a different release approach. Development and compatibility verification continue independently.
