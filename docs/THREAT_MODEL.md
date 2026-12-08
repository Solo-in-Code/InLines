# Threat model

## What In Lines protects

KeePass databases are already encrypted with the user's master password
(AES-256 or ChaCha20, Argon2/AES-KDF). In Lines adds:

1. **Confidentiality in transit**, including against future quantum computers
   ("harvest now, decrypt later").
2. **Authenticity**: only the user's paired devices can read or write a vault.
3. **Integrity and availability of the databases**: a database is never
   replaced by something that is not a complete, well-formed KDBX file whose
   hash matches what the peer announced, and no version is ever lost.
4. **Privacy**: no servers, no telemetry, no trackable broadcasts.

In Lines never sees, stores or needs the master password.

## Adversaries and controls

| Adversary | Capability | Controls |
|---|---|---|
| Passive network observer, now or later with a quantum computer | Records all traffic | TLS 1.3 with **X25519MLKEM768 only**; no classical-only fallback. Recorded sessions stay safe unless both X25519 **and** ML-KEM-768 are broken. |
| Active attacker on the network (Wi-Fi, ISP) | Intercepts, modifies, relays | Mutual authentication in the tunnel with **Ed25519 + ML-DSA-65** signatures bound to the TLS exporter and certificate. A relayed or replayed `Hello` fails. Device IDs are pinned at pairing. |
| Attacker who sees an invitation QR code | Has the one-time secret | The invitation works once, expires in 15 minutes, and also pins the inviter's ID. Users compare the short ID on both screens. |
| Stranger who connects to the listening port | Arbitrary TCP/TLS | Without a trusted identity or valid invitation, the connection is dropped before the device reveals anything about itself. Handshakes are limited in number and time. |
| A paired device that is compromised or buggy | Sends any index or data | It can only touch shared vaults, only with `.kdbx` names that pass validation, only with data that matches its own announced hash and parses as KDBX. Everything it replaces stays in the version store, and concurrent edits become conflict copies. A paired device can still push a validly-formed but malicious database, as any sync tool would allow. Remove or pause the device. |
| Other apps on the same device | Read app files | Secrets live only in the OS secure store (Keychain, Keystore, Secret Service, DPAPI); state files are encrypted with AES-256-GCM-SIV; Android uses no-backup storage and `FLAG_SECURE`. |
| Device thief | Has the device | Out of scope for In Lines: rely on device encryption and the KeePass master password. Keys are device-bound (`ThisDeviceOnly`, Keystore, DPAPI). |
| Supply-chain attacker | Compromises a dependency or CI | Small dependency set, crypto from AWS-LC, `Cargo.lock` committed, CI with read-only permissions and actions pinned by SHA, reproducible-build goal. |

## Cryptographic inventory

| Purpose | Algorithm | Post-quantum? |
|---|---|---|
| Key exchange | X25519MLKEM768 (TLS 1.3 hybrid, ML-KEM-768 = FIPS 203) | Yes (hybrid) |
| Bulk encryption | AES-256-GCM or ChaCha20-Poly1305 | Yes (256-bit keys; Grover leaves 128-bit security) |
| Device identity | Ed25519 + ML-DSA-65 (FIPS 204), both must verify | Yes (hybrid) |
| TLS certificate | Ephemeral self-signed Ed25519 (identity is proven in the tunnel, not by the certificate) | n/a |
| Hashing | SHA-256 | Yes (128-bit collision security against Grover-based attacks) |
| Local state | AES-256-GCM-SIV | Yes |
| Pairing proof, discovery tags | HMAC-SHA-256, HKDF-SHA-256 | Yes |

All primitives come from **AWS-LC** via `aws-lc-rs`/`rustls`. In Lines
implements no cryptographic primitive itself.

## Known limitations

* **iOS background**: iOS decides when background refreshes run, and peer
  connections cannot stay open in the background, so sync happens when the
  app is open or during short refresh windows.
* **No relay**: devices must reach each other directly (same LAN, VPN such as
  WireGuard/Tailscale, or a forwarded port). A relay would add a server to
  trust; if one is added later it will only ever see ciphertext.
* **Conflicts are not merged automatically.** Merging needs the master
  password, which In Lines deliberately never has.
* **A paired, compromised device** can replace a database with another
  well-formed one. The version history lets you roll back.
* The ML-DSA implementation and the hybrid TLS group are recent standards;
  pairing them with Ed25519 and X25519 means a flaw in either half alone does
  not break security.
