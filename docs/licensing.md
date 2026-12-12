# Licensing

The user selected **AGPL-3.0-only** for this project on 2026-12-12. The root LICENSE contains the unmodified SPDX license-list text, and Cargo metadata uses the same identifier. This selection leaves each original component notice applicable; NOTICE identifies the components and licenses/upstream preserves the source documents.

Redis-derived CLI logic, command metadata, hint vectors and text fixtures use pinned upstream commit 666220065b7cd5073fde6d176dbd278b510c263c. The original [Redis license](https://github.com/redis/redis/blob/666220065b7cd5073fde6d176dbd278b510c263c/LICENSE.txt) offers RSALv2, SSPLv1 or AGPLv3; this project selects its AGPLv3 option. Original BSD and CC0 component documents are retained as well.

LICENSE was copied from the SPDX AGPL-3.0-only text. Compared with the AGPL section in the pinned Redis document, its body words differ only in three http/https documentation URLs; neither document was edited. Source URLs, paths and hashes are recorded in licenses/upstream/PROVENANCE.json.

Before publishing executable archives, assemble the license/notice bundle for the actual locked Rust dependencies, Rust runtime, native OpenSSL and any bundled platform libraries. Record source/build provenance alongside the downloadable binaries. This source-license selection does not mark the binary packaging inventory or compatibility acceptance complete. See tasks/release-0.1.0.md for remaining release work.
