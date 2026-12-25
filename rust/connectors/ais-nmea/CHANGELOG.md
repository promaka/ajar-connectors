<!-- SPDX-License-Identifier: Apache-2.0 -->
# Changelog: ais-nmea

Changes to this one package, released on its own as the tag `ais-nmea-vX.Y.Z`.
The format is based on Keep a Changelog (https://keepachangelog.com). The
version follows semver, and the entity types and attributes it emits count as
its public interface: renaming or removing one is a major bump (see
CONTRIBUTING.md, "Releases").

## [Unreleased]

## [0.8.0] - 2026-12-23

### Added

- The `mqtt` transport is built in, with TLS and a broker login. It is inert
  unless the config sets `kind = "mqtt"`.

## [0.7.0] - 2026-12-17

### Changed

- Every field is sent as an attribute and none as metadata, under the names
  it had. Core governs the attributes the site's ontology declares and keeps
  the rest as metadata, so a field the ontology later declares is governed
  with no connector release. A site on Core 0.1.31 or earlier with
  `AJAR_ONTOLOGY_MODE=strict` refuses events with undeclared attributes.
- `mmsi` is the MMSI in nine digits, as `alt_id` is, and is omitted when the
  MMSI is 0 or longer than nine digits. `source_uid` carries the number as sent.
- An event with more than 64 fields, or a value over 4,096 bytes, is dropped,
  logged and counted in `connector_over_limit_total`, since Core would refuse it
  when a site relays it.

### Removed

- The warning for an attribute the ontology does not declare, and the
  `connector_ungoverned_total` metric. An unknown entity type is still logged.

## [0.6.7] - 2026-11-02

### Changed

- Code and documentation clean-up: source comments trimmed, the README rewritten as
  the single user-facing document. Some log lines and error messages are reworded.
  Emitted entity types, attributes and config keys are unchanged.
- The payload bit reader and per-vessel caches move to their own files, and one cache
  type replaces two copies.

## [0.6.6] - 2026-10-27

### Changed

- First release on its own, as the tag `ais-nmea-v0.6.6`: its own image, tarball
  and GitHub release. The image carries the `ajar.connector.version` and
  `ajar.contract` labels. No functional change since 0.6.5.

## [0.6.5] - 2026-10-24

The last release of the whole suite at one version. History up to here is in
the [repository changelog](../../../CHANGELOG.md).
