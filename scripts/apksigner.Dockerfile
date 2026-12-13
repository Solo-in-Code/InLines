# SPDX-License-Identifier: GPL-3.0-or-later
# Android's apksigner (and Java's keytool), from Debian's signed packages, for
# scripts/sign-release.sh. It runs with no network while the release key is in it.
FROM debian:trixie-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends apksigner \
 && rm -rf /var/lib/apt/lists/*
