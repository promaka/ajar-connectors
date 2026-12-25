<!-- SPDX-License-Identifier: Apache-2.0 -->
# Changelog: connectors

Changes to this one package, released on its own as the tag `connectors-vX.Y.Z`.
The format is based on Keep a Changelog (https://keepachangelog.com). The
version follows semver (see CONTRIBUTING.md, "Releases").

## [Unreleased]

## [0.8.0] - 2026-12-23

### Added

- `settings` shows what an instance is set to, changes where it gets its feed or where
  it delivers, and restarts it.
- `join` offers MQTT and asks for its topic, TLS and broker login. The check logs
  in to the broker and subscribes.

## [0.7.0] - 2026-12-03

### Added

- `ajar-connectors`, the one command for a machine that runs connectors:
  `setup`, `install`, `update`, `list`, `uninstall`, `join`, `request`, `run`,
  `start`, `stop`, `status`, `logs`, `check` and `remove`. It replaces
  `ajar-up` and the `ajar-doctor` binary.
