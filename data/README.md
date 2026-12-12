# Reference display fixtures

help.txt, version.txt and repl-help.txt capture stdout of the pinned official reference binary with --help, --version and bare HELP (C locale, no TLS). These are build-specific compatibility fixtures, not generated command documentation. Provenance: docs/reference.json and artifacts/reference/build-manifest.json. Upstream Redis source licensing applies to upstream text; project release licensing remains under review. The candidate embeds these bytes and never invokes the reference binary at runtime. TLS/other-build matrices need their own matching rendering.
