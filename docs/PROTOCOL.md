# Wire protocol (version 1)

## Transport

TCP (default port 22100) → TLS 1.3:

* key exchange: `X25519MLKEM768` only;
* cipher suites: `TLS13_AES_256_GCM_SHA384`, `TLS13_CHACHA20_POLY1305_SHA256`;
* ALPN `inlines/1`; no session resumption; no 0-RTT;
* both sides present an ephemeral self-signed Ed25519 certificate. Its
  signature in the handshake is verified, but the certificate itself carries
  no identity.

## Framing

`u32` big-endian length (1 … 4 MiB) followed by a
[postcard](https://docs.rs/postcard)-encoded `Message`. Every frame is
validated (name rules, list sizes, chunk sizes) before it is handled. A
connection that sends nothing for 180 s is closed; pings are sent every 60 s.

## Authentication

```
exporter = TLS-Exporter("EXPORTER-inlines-auth-v1", no context, 64 bytes)
body     = { protocol, ed25519_pk, mldsa65_pk, device_name, cert_sha256, pairing_proof? }
signed   = "inlines-hello-v1\0" ‖ role ‖ exporter ‖ SHA-256(postcard(body))
Hello    = { body, Ed25519(signed), ML-DSA-65(signed) }
```

`role` is 0 for the connecting side and 1 for the accepting side.

1. The initiator sends `Hello`.
2. The responder verifies both signatures, the protocol version, and that
   `cert_sha256` equals the hash of the certificate presented in TLS, then
   derives the device ID from the two public keys. It continues only if the
   device is trusted and not paused, **or** `pairing_proof` matches an open
   invitation:
   `HMAC-SHA-256(invite_secret, "inlines-pair-v1\0" ‖ exporter ‖ initiator_id)`.
   Otherwise it closes the connection without sending anything.
3. The responder sends its `Hello`; the initiator verifies it the same way
   and checks that the device ID is the one it expected.

If both devices connect to each other at the same moment, both keep the
connection opened by the device with the smaller ID.

## Messages

| Message | Meaning |
|---|---|
| `Vaults([{id, label}])` | Vaults the sender shares with the receiver. A vault is active when both sides list it. |
| `Index{vault, full, records}` | Full index (first message has `full = true`) or incremental update; ≤ 1000 records per message, ≤ 10 000 files per vault. |
| `Request{id, vault, name, sha256}` | Ask for exactly this content. |
| `ResponseStart{id, size}` / `ResponseError{id, error}` | Answer to a request. The sender re-hashes the file and refuses if it changed. |
| `Chunk{id, offset, data}` | ≤ 512 KiB, strictly sequential. |
| `Ping` / `Pong` / `Close{reason}` | Liveness. |

## File record

```
{ name, size, sha256, modified_ms, modified_by (u64), version: {u64 → u64}, deleted }
```

`modified_by` and the version-vector keys are the first 8 bytes of the device
ID.

## Invitation URI

```
inlines://pair?v=1&id=<base32 device id>&s=<base32 32-byte secret>&n=<name>&a=<host:port>…
```

## LAN discovery (UDP 22101, broadcast)

```
"INLD" ‖ 0x01 ‖ port (u16 BE) ‖ n (u8 ≤ 32) ‖ n × tag(8 bytes)
tag = HMAC-SHA-256(K_pair, "inlines-disc-v1\0" ‖ epoch (u64 BE, unix/300) ‖ sender_id)[0..8]
K_pair = HKDF-SHA-256(ikm = invite_secret, salt = "inlines", info = "inlines-discovery-v1")
```

Receivers accept the current epoch and the one on either side.
