# Requested public 0.1.0 release

The user requested a public GitHub repository, GitHub Actions builds for platform executables, and a 0.1.0 release after implementation and compatibility acceptance. This is authorized future release work; it is not evidence that compatibility or publication is complete.

Required deliverables:

- Public GitHub repository containing the reviewed source, provenance, test tooling and documentation. Retained local test artifacts and credentials must not be uploaded accidentally.
- A recorded redistribution/license decision for the implementation and each derived upstream asset. Current command metadata records upstream RSALv2 OR SSPLv1 OR AGPLv3 provenance; terminal code includes upstream copyright notices. No project-wide license has been selected yet. Do not invent a permissive license or remove notices.
- GitHub Actions matrix for Linux, macOS and Windows, with explicit architecture and TLS-feature scope. Buildability and runtime behavior must be checked on each advertised platform; Linux-only tests cannot establish cross-platform parity.
- Reproducible versioned executable archives, checksums, build/source provenance, and clean-environment smoke tests. Each TLS artifact must record its OpenSSL linkage/runtime requirements.
- Tag and GitHub release 0.1.0 with downloadable archives, documented supported platforms and accurately scoped compatibility results. Do not describe unvalidated platform behavior or held upstream faults as exact parity.

Current status: compatibility work remains active; no Git remote, workflow or public release has been created. Cargo package version is already 0.1.0; publish=false concerns Cargo registry publication and does not itself prevent GitHub executable releases.
