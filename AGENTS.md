<!-- SPDX-License-Identifier: Apache-2.0 -->
# AGENTS.md — authoring an Ajar connector

This file is the spec for adding a **new ingress connector** to this repo, written
so a coding agent (or a person) can follow it end to end. A connector turns one
native feed (a wire protocol, a legacy appliance's output, a STANAG set) into
**signed canonical Ajar events**. You write one thing: a parser. The runtime does
transport, key loading, mTLS NATS, sealing, health, and shutdown.

## The one interface you implement

```rust
pub trait FrameParser: Send + Sync + 'static {
    fn parse(&self, frame: &[u8]) -> Result<Vec<Event>, ParseError>;
}
```

`frame` is one unit as delivered by the configured transport. Return zero or more
canonical `Event`s. That is the whole contract.

## Non-negotiable rules

1. **Losslessness — seal the raw frame.** Put the exact bytes that produced the
   event into `Event.payload` (`.payload(raw)`), verbatim. Never decide a field is
   worthless by dropping it: anything you don't decode today must survive in the
   payload for a later ontology to extract. *A connector must not decide what is
   valuable.*
2. **Emit every decoded field as an attribute, and nothing as metadata.** Use
   `.attribute(key, value)`. Core sorts them: an attribute the site's ontology
   declares, with a valid value, stays governed; Core moves any other into
   metadata and still accepts the event. Do **not** consult the ontology to
   decide where a field goes. Keep an event to at most 64 fields and 4,096
   bytes in a value; the runtime drops one that is over. Absent stays absent:
   never invent a default (including hostility — emit it only if the operator
   configured one).
3. **Canonical names + units.** Declared attributes have declared units. Normalise
   to them (speed → m/s, vertical_rate → m/s, altitude → metres, angles → degrees)
   and keep the native value as its own attribute (`speed_kn`, `altitude_ft`, …). A
   value in the wrong unit passes validation and is silently wrong. `heading`
   (where the platform points) ≠ `course` (track over ground). Give a field the
   ontology does not declare a snake_case name and never rename it, so a later
   ontology revision can govern it under that name.
4. **Native identity → `source_uid`.** Emit the feed's own id (ICAO, MMSI, sysid,
   tail number, track number) as the `source_uid` attribute, so Core keeps
   each platform its own track. The event `id` is always a fresh UUID (`.new_id()`).
5. **Untrusted edge — never panic, never fabricate.** Bounds-check every read.
   Every failure is a typed error variant, not a panic or an unwrap on input. Reject
   malformed/oversized frames fail-closed.
6. **Any per-entity buffer must be bounded** (drop-oldest over a cap) and, if it
   drops, mark the event `payload_truncated=true` and count it. Only needed for
   connectors that correlate across frames — see `adsb`/`ais-nmea`.

## Which worked example to copy

- **Binary / bit-packed** (STANAG, TLV, framed records): copy **`klv`** (MISB ST
  0601, tag-length-value) for a tag-based format, **`gmti`** (STANAG 4607) for an
  existence-mask / segmented-packet format, **`asterix`** (EUROCONTROL CAT021/048/062 — FSPEC + compound items), or **`stanag4586`** (NATO UAS Control DLI — fixed-field big-endian wrapper + checksum, multi-message datagram).
- **XML** (situational-awareness / track feeds): copy **`tak-cot`** (Cursor-on-Target)
  for a flat attribute form, or **`stanag4676`** (NATO ISR Tracking — nested
  nitsRoot/track/segment/tp, namespace-prefix-agnostic, one event per track point).
- **Line/text records** (JSON, CSV, NMEA-like): copy **`ais-nmea`**, or use the
  config-driven **`generic`** connector with no new code at all if the feed is
  newline JSON/CSV.
- **Correlated multi-frame** (identity in one frame, position in another): copy
  **`adsb`** or **`mavlink`** for the carry-forward pattern.

## Files to produce (mirror an existing connector exactly)

`scripts/new-connector.sh <name>` writes every file below, registers the crate
in the workspace, and leaves a parser that builds and passes its tests. After
it runs, the one file to edit is the parser, `src/<name>.rs` with the
hyphens in `<name>` written as underscores.

```
rust/connectors/<name>/
  Cargo.toml            # copy asterix/Cargo.toml; rename to ajar-<name>;
                        #   its own `version` (start at 0.1.0) and
                        #   [package.metadata.ajar] release = false until it ships
  src/lib.rs            # pub mod <name>; re-export the Parser + Error + record types
  src/<name>.rs         # the parser: struct, error enum, FrameParser impl, tests
  src/main.rs           # ~20 lines of wiring; copy asterix/src/main.rs verbatim,
                        #   swap in your Parser type
  <name>.example.toml   # copy an existing one; set source_id, key path, transport
  README.md             # the user-facing docs; sections per STYLE.md
  CHANGELOG.md          # one entry per version; the release notes come from it
```

Then add `"<name>"` to `members` in `rust/connectors/Cargo.toml`. Transports are
config, not code — never write socket/file I/O; pick a `[transport]` kind in the
TOML: `udp`, `udp-multicast`, `tcp-client`, `tcp-server`, `http-server`, `file`,
`dir`, `exec`, `stdin`, `pcap-replay`, `serial`, `mqtt`, `rest-poll`, `ws-client`,
`dds`. [docs/transports.md](docs/transports.md) says what each needs. `tcp-client`,
`tcp-server`, `stdin` and `file` take a `framing`: `line`, `length-delimited`
(2-byte big-endian prefix) or `length-u32le` (4-byte little-endian prefix);
`exec`, `serial` and `dir` are line-only. Add a new framing in
`common/src/stream.rs` and in `common/src/file.rs`, which parses length prefixes
itself.

Each connector is versioned and released on its own. Once it ships
(`release = true`), every change that should reach a site bumps `version` in its
`Cargo.toml` and adds a `CHANGELOG.md` entry in the same PR; merging releases it.
Renaming or removing an entity type, attribute or config key it emits is a
major bump. See CONTRIBUTING.md, "Releases".

Settings only your connector understands go under `[options]`, which the
runtime carries as a TOML table: read it into your own struct with
`deny_unknown_fields`, as `sapient` does, so a typo is refused rather than
left at a default.

## EventBuilder cheat-sheet

```rust
EventBuilder::new(source_id, "mim:aircraft")   // namespaced entity type
    .new_id()                                   // fresh UUIDv7 event id
    .location(lat, lon, alt_m)                  // WGS-84 degrees, metres
    .timestamp(rfc3339) / .now()                // observation time
    .payload(raw_bytes)                         // RULE 1: the raw frame, verbatim
    .attribute(key, value)                      // RULE 2: every decoded field
    .attribute("source_uid", native_id)         // RULE 4: native identity
    .confidence(0.0..=1.0)                       // optional
    .build()?                                    // validates; propagate the error
```

## How to verify (must all pass before opening a PR)

```sh
cd rust/connectors
cargo test  -p ajar-<name>                       # unit tests you wrote
cargo clippy -p ajar-<name> --all-targets -- -D warnings
cargo fmt   -p ajar-<name> --check
cargo build --workspace                          # nothing else broke
```

Write tests from **real captured frames** where possible. For a format that a
legacy appliance *claims* to speak but mangles, capture what it actually emits
first (deploy a connector that seals raw and inspect `Event.payload`), then write
the parser against those real bytes and iterate until the tests pass. Include at
minimum: a happy-path decode, a checksum/validation-reject, a truncated-input
reject (proves no panic), and a raw-preserved-in-payload assertion.

## Code style

Follow [STYLE.md](STYLE.md). In short: no comment the code already says, no
module essays, no history in comments, no em-dashes or bold, no single-use
helpers, and a shared copy of anything three crates need.

## Definition of done

All four commands above pass, the code follows STYLE.md, and a change to a released connector bumps its
version with a changelog entry; the connector seals raw into payload, emits decoded
fields as attributes with canonical units, sets `source_uid`, and never panics on
malformed input. That's a mergeable connector.
