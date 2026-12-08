# Security policy

In Lines handles password databases, so security reports get priority.

## Reporting a vulnerability

Please report privately using **GitHub Security Advisories** (Security tab
→ *Report a vulnerability*). Do not open a public issue for security bugs.

Include the affected version or commit, the platform, and steps to reproduce.
You will receive an acknowledgement within 72 hours and a first assessment
within 7 days. Fixes are released as soon as possible and published as
advisories with credit (unless you prefer otherwise).

## Supported versions

Only the latest release receives security fixes until 1.0.

## Scope

In scope: the Rust core, the protocol, the platform apps, the build and
release pipeline.

Out of scope: the security of the KeePass database format and KeePass apps
themselves, and attacks that require a device already unlocked and
controlled by the attacker.

## Design documents

* [`docs/THREAT_MODEL.md`](docs/THREAT_MODEL.md)
* [`docs/PROTOCOL.md`](docs/PROTOCOL.md)
* [`docs/SUSHITRAIN_AUDIT_RESPONSE.md`](docs/SUSHITRAIN_AUDIT_RESPONSE.md)
