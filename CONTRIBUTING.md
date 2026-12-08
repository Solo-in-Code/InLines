# Contributing to In Lines

Thank you for helping. In Lines handles password databases, so correctness and security come first.

## License of contributions

By submitting a contribution (a pull request, a patch, or any other change), you agree that it is
licensed under the **GNU General Public License, version 3 or (at your option) any later version**,
**together with the additional permission in [APP_STORE_EXCEPTION.md](APP_STORE_EXCEPTION.md)**, so
that In Lines can keep being published on app stores. You keep the copyright of what you write.

Please do not contribute changes to the logo files listed in [Branding/README.md](Branding/README.md)
unless the project asked for them: the logo is not under the GPL.

New source files start with:

```
// SPDX-License-Identifier: GPL-3.0-or-later
```

(or the comment syntax of the language).

## Before opening a pull request

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

- Keep the core free of `unsafe`, `unwrap`, `expect` and `panic!` outside tests (the lints enforce
  it).
- Any change to the protocol, the cryptography or file handling needs tests, and an update to
  `docs/PROTOCOL.md` or `docs/THREAT_MODEL.md` when the behaviour changes.
- Security problems are reported privately: see [SECURITY.md](SECURITY.md).
