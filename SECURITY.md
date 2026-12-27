# Security policy

## Supported versions

Only the latest [release](https://github.com/marmotz/graphene-term/releases) receives
security fixes. A fix ships in the next release and is not backported to older versions.

## Verifying a release file

Release files have a checksum and a build provenance attestation: see
[Check a download](docs/en/installation.md#check-a-download).

## Reporting a vulnerability

Do not open a public issue, discussion or pull request for a vulnerability.

[Report it privately on GitHub](https://github.com/marmotz/graphene-term/security/advisories/new).
This is the only channel for vulnerability reports.

Please include:

- the version of Graphene (`graphene --version`);
- your system (distribution or macOS version, Wayland or X11);
- the steps to reproduce the problem, with any file or output sequence needed to trigger it;
- what an attacker can gain from it.

Remove passwords, tokens and other secrets from the logs and screenshots you attach.
