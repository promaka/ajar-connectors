<!-- SPDX-License-Identifier: Apache-2.0 -->
# Changelog

All notable changes to this project are recorded here. The format is based on
Keep a Changelog (https://keepachangelog.com).

Two version lines are tracked here (see docs/how-it-works.md):

- **SDK** — semantic versions (`v0.x` for now), one number across Rust, Go,
  Python and C++, released as the tag `vX.Y.Z`. The source API may change between
  minor versions before `1.0`; none of those changes alter the wire bytes.
- **Wire contract** — `contract-v1`, frozen and additive-only. A connector built
  against `v0.1.0` stays accepted without rebuilds.

From 0.6.5 on, each connector is versioned and released on its own, and its
changes are recorded in its own changelog, e.g.
[`rust/connectors/adsb/CHANGELOG.md`](rust/connectors/adsb/CHANGELOG.md). The
entries below 0.6.5 cover the whole suite as it was then released together.

## [Unreleased]

### Changed

- Each connector, tool and the connector Helm chart now carries its own version
  and is released on its own tag (`<name>-vX.Y.Z`, `chart-vX.Y.Z`) when a bump
  merges; a `vX.Y.Z` tag now releases the SDK only. Images are labelled with
  the connector's version and the contract it emits (`ajar.contract`). See
  CONTRIBUTING.md, "Releases".

## [0.6.6] - 2026-11-02

### Changed

- SDK documentation clean-up in Rust, Go, Python and C++, and `SealError` in Rust now
  uses `thiserror` with the same error text. No wire change.
- Rust: the `consumer` feature uses `async-nats` 0.53. A program that passes its own
  `async_nats::Client` moves to 0.53 as well.

## [0.6.5] - 2026-10-24

### Added

- `ajar-sapient`: SAPIENT (BSI Flex 335) ingress, the UK MOD counter-UAS
  interface between sensor edge nodes and a fusion node. As the fusion
  node's message handler it accepts edge nodes over TCP, acknowledges their
  registrations and takes their reports; as a subscriber it listens to a
  fusion node's output or replays a capture. Detection and track reports,
  status reports, registrations and alerts become events under the
  `sapient:` types, a fragment shipped beside the binary for
  `ajar onboard --type-spec`; range-and-bearing reports are geolocated
  against the reporting node, velocities become speed and course in the
  contract's units, and every message is sealed verbatim. The published
  schema is vendored and compiled in `ajar-sapient-wire`, with the v1.0
  schema behind a feature for a site still on it. Image, tarball row and
  catalogue entry included.
- `ajar-sapient-egress`: the other direction. Ajar registers with a SAPIENT
  fusion node as a sensor node, with the registration the standard requires,
  reports status on the cadence it declared, refuses tasks, and carries each
  governed event Core releases as a detection report with the standard's
  identifiers, a WGS-84 position and an ENU velocity; an object keeps its
  identifier across reports, so the fusion node sees a track. Every envelope
  is verified under the egress key first. Reports are buffered, bounded,
  while the fusion node is unreachable, and the link re-registers on
  reconnection. Image and catalogue entry included.
- `ajar-feed-synthetic` gains a seventh sensor: a counter-UAS radar speaking
  SAPIENT on TCP 30335, registering, reporting status with its position, and
  reporting the fixture's uncrewed aircraft by range and bearing once a
  second, so the SAPIENT ingress commissions against the same scenario as
  every other connector, and the same aircraft arrives from its autopilot
  and from a radar that does not know what it is.
- `framing = "length-u32le"`, the 4-byte little-endian prefix SAPIENT and
  other protobuf streams use, on every stream transport; the `file` and
  `stdin` transports now take a `framing` too, so a binary capture replays
  from the start frame by frame.
- `ajar-tak-egress` delivers to ATAK's mesh with no TAK Server:
  `url = "udp://239.2.3.1:6969"` sends each governed CoT event as one
  datagram onto the mesh SA multicast group, so every TAK client on the same
  network shows the picture with no enrolment or certificates. The TLS path
  to a TAK Server is unchanged; its certificate files are now required only
  for it, and a config that names a server without them is refused at load.
- A `.dockerignore`, so a container build ships the sources to the daemon
  rather than every build directory under the checkout; on a developer's
  machine that was most of the build time.
- Every verifying consumer reads Core's signed channel, `ajar.egress.signed.>`,
  where each released event is published sealed under the egress key in the
  same envelope layout as ingest, from Core 0.1.28: the SAPIENT and generic
  egress defaults, and the consumer examples in the Rust, Python and Go
  SDKs. The rendering subjects (`cot`, `geojson`) carry plain renderings,
  which the TAK egress relays verbatim and which do not verify.
- `[options]`: a connector-specific settings table the runtime carries
  untouched, so a connector can take its own keys without a change to the
  shared config.

### Changed

- The runtime treats every namespace other than `mim:` as the operator's
  to govern: a type fragment registered with Core, such as `sapient:`, is
  checked by Core against what was registered, as vendor `x:` types always
  were, rather than warned about here as unknown.

## [0.6.4] - 2026-10-23

### Added

- `scripts/new-connector.sh <name>`: scaffolds an ingress connector on the
  shared runtime. The crate it writes builds, runs, prints its profile and
  passes its tests before the parser is written; the one file to edit is
  the parser, and the tests pin the rules every connector keeps.
- Images for every ingress and egress connector: `gmti`, `klv`,
  `stanag4676`, `stanag4586` and `generic-egress` join the matrix, and
  `doctor` with them so a cluster runs diagnostics from the same registry.
  The out-of-the-box sidecar set is now the whole suite.
- `scripts/footprint.sh`: builds one connector, pushes a feed of records
  through it to a bus, and prints binary size, resident memory and
  throughput, so the README's footprint figures can be reproduced on any
  machine.

### Changed

- The runtime reports once at start-up when the configured entity type is
  not in the ontology, since Core rejects such events on every site, and
  counts them under `connector_ungoverned_total` with the undeclared
  attributes it already counted. The per-attribute warning states Core's
  handling: quarantined into metadata on a default site, the event rejected
  on a strict one. The ontology gains `knows_type()` for the check.

### Documentation

- The README's new-connector section names its two routes: a parser on the
  shared runtime, scaffolded and deployed as a sidecar, and a standalone
  program from the templates. Its container section builds any connector's
  image locally with the parameterised Dockerfile, before the private
  registry. The embedding section shows the three calls in Rust and Go
  alongside Python, and the first local run of a prebuilt or generic
  connector says what to expect before a broker is reachable. The health
  port, the transport lists and the undeclared-attribute wording now agree
  across the README, the onboarding guide, the brief and the authoring
  specification, and the brief's unit example and conformance link are
  corrected.
- Registration is with whoever runs Core, and the README now says what that
  means when it is you: the one `ajar onboard` command on the Core host that
  writes the packet `ajar-up` consumes. A footprint section states what a
  connector needs and costs: binary, image and tarball sizes, memory and CPU
  measured at idle and under load, the ports in and out, and the measured
  time budgets from the quickstart stopwatch to a cold container build.
- Every command in the onboarding guide now does what the guide says, each
  verified by running it: the derived-event producer snippet awaits the two
  calls the library actually exposes; the consumer delivery flags are shown
  writing an egress config that the egress connector then runs; `--no-exec`
  and `--check` are described per role; the vendor-held key recipe extracts
  the seed the connector loads; the conformance gates run one per line from
  the repository root, with the C++ build step included; the air-gap recipe
  vendors all three Rust workspaces, writes the cargo config, and manifests the
  files it produced; and a template-based connector is told how its profile
  is built.
- Every guide, the SDK headers and the validator messages now state what Core
  does with a name it does not govern, as Core confirms it: an unknown entity
  type is rejected; an undeclared attribute, or a value outside its
  vocabulary, unit or range, is quarantined into metadata on a graceful site,
  where it is kept and signed but invisible to policy and the typed picture,
  and rejects the event on a strict site. Earlier notes in this changelog, and
  the guides, described such fields as discarded or not delivered; on a
  graceful site they were kept, as metadata.

### Security

- rustls 0.23.45 to 0.23.46, rustls-webpki 0.103.15 to 0.103.16, tokio
  1.53.1 to 1.54.1 and webpki-roots 1.0.8 to 1.0.11 in every workspace, for
  RUSTSEC-2026-0346 to 0349 (rustls: session values' debug output exposing
  TLS secrets, buffered data sent to the outer server after an ECH
  rejection, unbounded certificate decompression before authentication, and
  a key-exchange downgrade by an unauthenticated ServerHello),
  RUSTSEC-2026-0382 (rustls-webpki accepting distrusted intermediates),
  RUSTSEC-2026-0381 (webpki-roots trusting distrusted emSign intermediates)
  and RUSTSEC-2026-0386 (tokio's AsyncFd constructors breaking I/O safety).
  rustls is the TLS under every connector's mTLS link to the bus and under
  the egress relays.

## [0.6.3] - 2026-09-20

### Security

- rustls 0.23.43 to 0.23.45 in every workspace, for RUSTSEC-2026-0285:
  TLS 1.3 handshake messages were accepted across encryption level
  boundaries. rustls is the TLS under every connector's mTLS link to the
  bus and under the egress relays, so this ships as a patch release.

## [0.6.2] - 2026-09-14

### Added

- Ontology contract revision 4 (`mim-5.3-conformant-4`) re-vendored: sixteen
  optional attributes for emitter parameters and a sensor's own footprint, the
  platform and observer links, all on `mim:equipment` and `mim:sensor`. Additive
  over revisions 1 to 3: nothing removed, renamed, narrowed or re-parented.
- The ASTERIX radar heartbeat promotes four fields a consumer could not see
  into their governed homes: the antenna rotation period becomes `scan_period_s`
  and, because a heartbeat is published once per north marker, the report rate
  `update_interval_s`; the I034/100 polar window becomes
  `coverage_bearing_start_deg`, `coverage_bearing_end_deg` and
  `detection_range_m` in metres. The native nautical miles stay in metadata.
- The CoT connector reads the `<track>` element, so course and speed reach the
  governed attributes our own guide has always said they map to. CoT states
  both in the contract's units, so nothing is converted. A malformed value is
  skipped without losing the track, and a course outside a circle or a negative
  speed is not published as a number.
- `ais-nmea` joins the container image matrix. It is the only decoder for MMSI
  and navigational status, so a maritime site can now deploy it as an image
  rather than only from the tarball.
- `ajar-feed-synthetic`: one fixture, six sensors, on every connector's real
  wire format. A conformance and commissioning source, for building against
  before equipment arrives and for commissioning connectors before real feeds
  are switched in: a container ship seen by AIS and by a coastal radar, an
  airliner by ADS-B and by the radar's system track, a navigation radar on
  the ship heard by an ESM receiver, an uncrewed aircraft on MAVLink, a shore
  party on CoT. Each sensor emits only what that sensor carries and lags by
  its own latency, so a consumer meets the gaps and the two clocks a real
  deployment has. Cadences are the protocols' own, and every object runs a
  racetrack so the fixture holds for as long as the feed runs. The ESM intercept carries the full revision 4 emitter
  fingerprint and names both the platform it sits on and the receiver that
  heard it, so the hardest association case in the scenario resolves. Every
  generator is proven against the decoder that reads it, in the same
  workspace, and the MAVLink encoder checks itself against the connector's
  reference frame before the first packet leaves. Ships as its own image,
  `ajar-connector-feed-synthetic`, with the ESM mapping in the tarball's
  configs as `esm-synthetic.example.toml`.
- A `[marking]` block in every connector's config. Core's clearance rules read
  a classification, releasability, policy and caveats off each event's policy
  tags, and nothing on the way in set them, so every event from a stock
  connector arrived unclassified. The block is the operator's assertion about
  a feed, stamped by the shared runtime on every event before sealing so the
  marking is inside the signature. Every field is optional and any one is
  enough; a training feed marks itself `caveats = ["EXERCISE"]` alone. The
  block is a floor: every event leaves with one `class:` tag, the higher of
  the wire's and the operator's, and the wire's other tags stay beside it. A
  level outside the five refuses to start rather than shipping unclassified
  events, and `ajar-doctor` prints the exact tags a config stamps before any
  event flows.

### Added (runtime)

- Every connector now reports an attribute its event's own type does not
  govern: once per name in the log, and as `connector_ungoverned_total` on
  the metrics endpoint. Core does not deliver such attributes, so a mapping
  that loses a field now has a symptom on the producer's side. A shared
  `governed` routing helper puts a value in the governed attribute when the
  type declares it and in metadata otherwise, and the ASTERIX and STANAG 4676
  connectors use it for the domain, the Mode 3/A code, and the 4676 fields the
  contract does not yet declare, so nothing is lost at the boundary.
- STANAG 4676 reads the 4774 policy identifier, which is authoritative for the
  `policy:` tag when present; the label's own wording decides only when the
  message states none. A classification string the normaliser cannot read is
  stamped at the top level rather than left unclassified, with the raw string
  in metadata.

### Changed

- The release tarball is connectors only. A test source ships as its own
  image, pulled on purpose, and is never bundled with the product: the
  synthetic feed and the example publisher are no longer in the tarball, and
  the collect step asserts it.

### Fixed

- STANAG 4676 emitted its confidentiality label as a raw policy tag (`NATO
  UNCLASSIFIED`), which Core's policy engine does not read, so the one feed
  that carried a classification produced no label. The label is now
  normalised into the tags Core reads (`class:unclassified` and
  `policy:NATO`), with the raw wire string kept in metadata, and a spelling
  the normaliser does not know goes to metadata alone rather than becoming a
  tag nothing reads.

- Attributes are governed per entity type and are not inherited, which is how
  Core reads them. Both validators walked the parent chain instead, so they
  were more permissive than the enforcer and accepted mappings Core does not
  deliver. The Rust and C++ checks now look an attribute up on the event's
  own type, one declaration per type, and the fault names the ancestor that
  does govern the attribute so the mistake is stated rather than guessed at.
  The inheritance claims are out of both APIs' documentation.
- Two connectors emitted `environment` on types that do not govern it, so the
  domain was silently discarded at the boundary: ASTERIX on every configured
  vessel or land-vehicle class, and STANAG 4676 on an operator's typed
  override. The attribute now rides only on the untyped class, where the
  ontology governs it, because a typed class already implies its domain.
- The ASTERIX ontology gate declared every type against every attribute in one
  bucket, which is what hid that: it is now one declaration per type, the same
  shape Core enforces.
- The radar heartbeat promotes the polar window into the sensor's footprint
  on a north marker only. On a jamming strobe the same item is the extent of
  the jammed sector, and it now stays in metadata there.
- A bare CAT010 surface plot no longer claims to be a vessel. A radar return is
  a domain, not an identification, so an unidentified plot is the untyped class
  with the domain the operator states in `[entity_map] cat010_domain`, nothing
  claimed if they state none, and a typed class only when the report identifies
  the target. A domain value outside the ontology's vocabulary is refused rather
  than passed through to be quarantined. The example config recommended the
  wrong thing and now matches the guide.

## [0.6.1] - 2026-09-09

### Added

- Ontology contract revisions 2 and 3 (`mim-5.3-conformant-3`) re-vendored.
  Additive over revision 1: five types (`mim:vehicle`, `mim:surface-vessel`,
  `mim:subsurface-vessel`, `mim:government-organisation`,
  `mim:military-organisation`), the accuracy attributes, governed identity
  (`alt_id`, `alt_id_standard`), and a `mim` field on every attribute naming
  its MIM 5.3 element. Nothing removed or renamed; four types gained a new
  parent with the old one still an ancestor, so inherited attributes are
  unchanged. Partners may emit the new types; the validators that exist (the
  Rust connectors' and the C++ SDK's) accept the revision.
- Governed identity from every connector that knows its standard: ADS-B and
  ASTERIX Mode S reports carry the ICAO address as `alt_id` under `ICAO24`,
  ASTERIX tracks the track number scoped by category and SAC/SIC under
  `ASTERIX` (and the radar heartbeat its SAC/SIC), AIS the nine-digit MMSI
  under `AIS`, MAVLink the system
  id under `MAVLink`, STANAG 4676 the track UUID under `STANAG4676`, CoT the
  uid under `CoT`. A consumer correlates on one attribute pair without knowing
  the producer. `source_uid` metadata is unchanged.
- Position and kinematic uncertainty in the contract's attributes wherever the
  wire states it in metres: ASTERIX CAT010 deviation of position and CAT062
  estimated accuracies (position horizontal and vertical, speed), and the
  MAVLink 2 GPS_RAW_INT extensions (position horizontal and vertical, speed,
  heading), on the event whose fix stated them. A per-axis pair becomes its
  root sum square with the axes kept in metadata; a zero, absent or
  out-of-range figure is not known, never zero metres. Unitless figures such
  as NMEA HDOP are left as they were rather than dressed up as metres. The
  connectors set the identity pair through one shared helper that refuses an
  empty or oversized identifier.

## [0.6.0] - 2026-09-07

### Added

- `dds` transport: any connector can read its data from a DDS topic, the bus
  inside naval combat systems and under ROS 2. The connector joins the domain
  as one more reader on a topic the ship's or the robot's own systems already
  publish; nothing on their side changes, and the bytes are signed as they
  cross. Pure Rust, behind the `dds` feature, shipped in every ingress
  connector, the doctor and `ajar-up`, inert unless a config says
  `kind = "dds"`; a lean build is `--no-default-features`.
  Each sample is delivered as its serialized body, the contents of a
  `sequence<octet>` field (raw protocol bytes such as ASTERIX blocks) or the
  text of a `string` field (a ROS 2 `std_msgs/String`, a JSON line), by the
  `payload` setting; samples are buffered until the connector reads them, up
  to a stated bound of 4096, so a burst is not overwritten by the DDS default
  of keeping only the latest. A sample larger than the frame limit is dropped
  whole, never truncated. A dual-NIC box pins discovery to one interface. Only
  the default partition is joined. The doctor's transport step tells a silent
  topic's causes apart: no publisher, the topic published under another type
  name (and which one to set), the same topic and type that will not pair
  (QoS or partition), or a domain that is not reachable at all. A config that
  names a transport this binary was built without says so instead of guessing
  a typo. Gated by loopback tests through the transport and the probe, and by
  an interoperability job that receives a ROS 2 message from Fast DDS and from
  Cyclone DDS publishers.

## [0.5.11] - 2026-09-05

### Added

- ASTERIX CAT010 and CAT034. CAT010 surface movement reports (airport surface
  radars and multilateration, and the sea-surface output of coastal and naval
  surveillance radars) decode in all three position forms: WGS-84, polar in
  metres, and Cartesian offsets, the latter two geolocated against the
  configured radar site with no slant correction since the target is on the
  surface. The operator chooses what a surface target is with `[entity_map]
  cat010 = "mim:vessel"` (or `mim:land-vehicle`); unset, the report's own
  content decides. Standard deviation of position, target size and
  orientation, vehicle fleet and sensor technique ride as metadata. CAT034
  radar service messages stop being skipped: status (NOGO, processor and
  transmitter overloads, monitoring, time source) is merged per radar across
  messages and published once per antenna rotation as a signed `mim:sensor`
  heartbeat carrying rotation period and the radar's own position; jamming
  strobes publish with their polar window; sector crossings are counted, not
  published. New counters: north markers, sector crossings, jamming strobes,
  and heartbeats sent while degraded. Gated by decoder tests for every
  position form, the status merge and recovery, one datagram publishing the
  heartbeat and the tracks behind it, the fuzz harness over both new
  categories, and an ontology check that every type and attribute the
  connector can emit is declared.

- The verified consume side in Go and Rust, mirroring the Python consumer:
  verification is structurally unskippable in all three. Go's
  `VerifyingHandler` wraps a per-event handler so only events whose
  signature verified under the egress key reach it (the SDK stays
  transport-free; the subscription is yours). Rust's
  `consumer::verified_events` (behind `features = ["consumer"]`, keeping the
  default crate transport-free) turns a subscription into a stream that
  yields only verified events. Both carry the self-consume guards
  (`skip_source_ids`, skip-derived) and accept/reject/skip counters, and
  both are wire-gated against a real broker with exact counts.

- `ajar::verifying_handler` (C++): the same verified consume side for the
  desktop C++ SDK, completing the set in all four languages. It returns a
  callable that takes each raw message from whatever transport the embedder
  already runs and invokes their callback only with events that verified
  under the egress key and passed the self-consume guards
  (`skip_source_ids`, `skip_derived`), with accept/reject/skip counters. No
  new dependency and no transport in the SDK; `ajar::verify()` remains the
  raw primitive. Gated by a conformance test running the same adversarial
  five-event scenario as the other three languages.

- `ajar_connector.consumer` (Python, `pip install "ajar-connector[consumer]"`):
  the consume side of the SDK, mirroring the producer module. One call
  subscribes to governed egress and yields only events whose signature
  verified under the deployment's egress key - verification is structurally
  unskippable, tampered events are counted and dropped inside the loop, and
  the self-consume guards (`skip_source_ids`, `skip_derived`) are arguments
  instead of a pattern every platform rediscovers. The derive-loop example
  now uses it, and the wire gate proves accept/reject/skip against a real
  broker.

- `pcap-replay` transport: any connector replays a recorded capture (classic
  pcap, Ethernet/IPv4/UDP, optional port filter) with the original
  inter-packet timing, scaled by `speed`, long recorder-idle gaps clamped,
  `loop = true` for demos. Capture noise (ARP, other ports) is skipped and
  counted; a pcapng is named with its one-line conversion instead of a
  cryptic magic-number error; a torn tail replays what was captured. The
  doctor preflights the capture file and reports the datagram count. This is
  the evaluate-on-your-own-recording path: a radar log becomes a live
  governed picture with a three-line transport block.

- `ajar-up --check`: verify and validate a packet, then exit 0, for both
  roles - the one-line CI assertion the cross-repo smoke wanted. For a
  producer packet it is `--no-exec` (verify, place, configure, preflight)
  plus a stable `check passed:` line; for a consumer packet it validates the
  subject, egress key and referenced files without subscribing.

### Fixed

- ASTERIX CAT021 emitter category was published as an `aircraft_type`
  attribute, which the ontology does not declare, so Core quarantined it
  silently on every event. It is now `emitter_category` metadata, which is
  always kept. Found by the new ontology gate in the connector's tests.

- The first-hour errors a stranger actually hits now say what to do. A typo
  in a config field or a transport kind is answered with the closest valid
  name (`did you mean the field nats_url?`) instead of only the list of
  every name. A missing signing key says that `ajar-up` places it from the
  packet, or where a self-generated one goes. A broker that cannot be reached
  no longer produces an endless stream of `client error: nats: IO error` at
  INFO with no address: the connector logs once, then every 30 seconds, which
  address failed, what the OS said, that it keeps retrying and spools, and
  that `ajar-doctor` tests the endpoint; async-nats's own event chatter is
  quiet by default. `ajar-up` given a file that is not a tar says it is not a
  packet and what a packet is, and a missing packet path says what file to
  look for. Each message is asserted by a test. The doctor's hints and the
  links in HOW_IT_WORKS and COMPATIBILITY now point at the rewritten
  onboarding guide's sections rather than the old numbered ones.

## [0.5.10] - 2026-09-02

### Added

- `ajar-up <packet.tar>`: one command from the operator's vendor packet to
  flowing events, both directions. The packet's manifest signature is
  verified under the deployment's egress key (domain-prefixed, sibling
  signature file), every public file is checked against its pinned sha256,
  credentials are placed with tight permissions, the connector config is
  synthesized from the manifest, and the doctor preflight signs off before
  anything starts. Producer packets end with the named connector running
  (the signing seed resolves by precedence: `--signing-key`, a file already
  at the manifest's path, or the mint-flow seed in the tar). Consumer
  packets end with a verified tap: every received event is verified under
  the egress key and accepted payloads stream to stdout, with rejections
  counted and never handed over; `--to-tak`/`--to-http` instead generate a
  ready egress-connector config, validated against the packet's `formats[]`
  and subscribed to the format's own egress slug. An unknown manifest major
  is refused. The gate runs the full loop against real brokers and real
  binaries: packet to governed event verifying under the packet's own seed,
  tap accepting the signed and refusing the tampered, and a tampered packet
  refused before anything is trusted.

### Added

- The quickstart is now a measured number: a CI job follows the README's
  prebuilt-connector path on a cold machine, from nothing to the first
  governed event verified and stored, and fails past the fifteen-minute
  budget. A gate walks every shipped example config: it must parse strictly,
  point the signing seed at the `.seed` file, and (for generic mappings)
  pass the same ontology check the connector enforces at boot, so a config
  copied verbatim cannot ship events Core discards. Release tarballs now
  carry the example configs and the onboarding docs alongside the binaries,
  and the release publishes an SPDX software bill of materials.

## [0.5.9] - 2026-09-02

### Fixed

- The shipped example configs pointed `signing_key_path` at the `.key` PEM
  (the mTLS key) instead of the `.seed` the loader accepts, and the generic
  examples used an unregistered entity type and mapped `confidence` as an
  attribute, where it is silently quarantined instead of populating the
  event's first-class field. The generic connector's boot-time ontology gate
  validated the mapping's native field names instead of the Ajar attribute
  names it actually emits.
- The README's build commands run from the repo root as written, the
  connector table lists every shipped binary including the egress connectors
  and the doctor, the transports table reflects that serial ships in the
  AIS/NMEA binary, `AJAR_REQUIRE_TLS` is documented, and the metrics list
  matches what `/metrics` exports.

- A config typo is an error naming the field, not a silently applied
  default: unknown keys are rejected across the connector config, transports,
  `[spool]`, `[sensor]` and the egress config (the generic mapping stays
  free-form by design, and `[mapping]` remains the one tolerated extension
  section).
- Multicast on a dual-homed box can name its interface: `bind` with a real IP
  joins on that NIC (it was silently ignored), and a new
  `transport.interface` field overrides it. UDP socket errors now name the
  bind, group and interface involved; an IPv6 bind is refused with the fix
  spelled out instead of a bare OS error.
- Spool appends that fail (disk full, permissions) are counted as
  `connector_spool_failed_total` and logged as lost, instead of incrementing
  `connector_spooled_total` for events that never reached disk. The health
  endpoint no longer wedges on a connection that sends nothing.
- ajar-doctor preflights the native-feed transport: a real multicast
  join-and-leave on the configured interface, and serial device presence and
  readability with the dialout fix spelled out. A failover `nats_url` has
  every endpoint probed, so a dead standby is named before the drill finds
  it; a `tls://` anywhere in the list demands TLS.

- ais-nmea no longer rejects the rest of a bridge bus: heading, depth, wind
  and other short NMEA sentences sharing the wire with AIS are ignored and
  only sentences claiming to be AIVDM/AIVDO are held to AIVDM shape. TTM
  targets with lost/acquiring status still produce no event but are counted
  (`ttm_non_tracking_total`).
- asterix decodes every data block in a datagram instead of only the first
  (radar heads interleave CAT034 service messages with CAT048 targets);
  unmodelled categories are skipped and counted. Simulated, test and
  field-monitor reports (I048/020) are counted and kept out of the picture.
  Mode 3/A and flight level honour the V/G validity bits. CAT048 range is
  projected from slant to ground range using the decoded flight level and
  the configured site elevation before geolocation, and parse errors name
  the category and lengths involved.

### Added

- Generic egress can label every delivered object with a STANAG 4774-shaped
  confidentiality label, projected from the event's policy tags: `class:*`
  becomes the classification, `rel:*`/`releasable:*` become a Releasability
  category, under a deployment-configured policy identifier. A projection by
  design: enforcement is unchanged everywhere, classification vocabulary
  passes through rather than being reinterpreted, `policy_tags` remain in
  every delivered object as the source of truth, and the block is opt-in so
  no existing consumer's format changes. The binding of label to data is the
  sealed envelope the tags already live in, signed at origin and re-signed
  by the egress authority.

### Fixed

- A comma-separated `nats_url` now actually fails over. The list form was
  accepted but reached the client as one unparseable address, so a two-box
  config never connected. The connection layer splits the list, any `tls://`
  entry demands TLS for the whole connection, and a gate pins the behavior
  against two real brokers: kill the connected box and the survivor carries
  the traffic.

### Changed

- The shipped `ajar-ais-nmea` binary reads serial out of the box: real
  bridges deliver NMEA over RS-422/RS-232, so the `serial` transport is now a
  default feature of that connector instead of a source-only build option.
  `--no-default-features` restores the lean build. The example config shows
  the serial block and the usual permission fix.

## [0.5.8] - 2026-09-01

### Added

- `ajar_connector.producer` (Python, `pip install "ajar-connector[producer]"`):
  a drop-in module for platforms that consume governed events and publish
  derived assessments back. `connect()` returns a handle (mTLS, fail-closed on
  partial TLS config); `publish_assessment()` builds, seals and publishes one
  event, with `model` and `derived_from` as required arguments because the
  boundary refuses derived events without lineage. The envelope is the SDK's
  `seal()`, byte-identical to any connector's, and every publish carries
  `Nats-Msg-Id`. The wire gate runs against a real nats-server in CI, and
  `examples/derived_producer.py` shows the consume-derive-publish loop end to
  end; the one call a platform adds is marked in the example.

### Added

- Store-and-forward disk spool (#76), for forward-deployed connectors on
  intermittent links. With `[spool]` configured, a connector that cannot reach
  NATS queues sealed events in a bounded on-disk segment log instead of
  shedding them, and replays them in order when the link returns: minutes of
  outage become replication lag, not loss. The spooled bytes are the sealed
  envelope exactly as the bus would have carried it, signed before publish, so
  replayed events verify under the connector's registered key with no
  re-signing and the observed_at/received_at delta is the replay evidence.
  The drain is paced (`drain_rate`, set from the operator's registered rate)
  because over-rate events are shed by the ingest limiter, and the replay
  cursor advances only on a JetStream publish acknowledgement (falling back
  to publish+flush against a plain-NATS sink). Bounding is drop-oldest, with
  drops counted; records that fail signature verification on drain (disk
  corruption) are counted and skipped, never published. Spool depth and drain
  progress are exposed on `/metrics`. One line enables it
  (`spool = "/var/lib/ajar/spool"`); the `[spool]` table tunes the bound and
  pace. `ajar-doctor` gains a spool step: it proves the directory is writable,
  reports any backlog waiting to drain, and teaches the one-liner when no
  spool is configured. The acceptance gate runs a real nats-server in CI:
  killed mid-stream, restarted, every outage event delivered byte-identical
  exactly once at the paced rate.

### Added

- `ajar-doctor`: one command to run when a connector publishes nothing. It
  walks the onboarding steps in order against the connector's own config and
  environment: config parse, signing key format and permissions, registration
  (against a local sink's `sources_dir`, or printing the exact public key the
  operator must hold), DNS and TCP reach, the fail-closed TLS policy table,
  certificate files (pair match, CN = `source_id`, validity), a live TLS
  handshake with named causes (wrong CA, missing or mismatched SAN, expired or
  postdated certificates, a server refusing the client certificate, an
  authorization refusal after a good handshake), and clock skew against the
  server certificate's validity window. Every failure prints what to do, not
  just what went wrong. Read-only on the wire: it never publishes an event.
  With a config file it reads exactly what the connector reads; with none it
  reads `NATS_URL`, `AJAR_SOURCE_ID` and `AJAR_SIGNING_SEED`, so a connector
  embedded in your own process is diagnosed with zero files.
  Each diagnosis is pinned by an integration suite that fabricates its failure
  mode against real listeners on loopback.

### Fixed

- Every connector publish now sets the `Nats-Msg-Id` header to the event id.
  Core's ingest stream has always kept a 120-second duplicate window keyed on
  that header; no publisher sent it, so retransmissions and reconnect races
  could be stored twice. The shared runtime and the Rust, Go and Python
  examples set it on every publish, and each SDK now carries the contract as
  code for embedders publishing with their own NATS client:
  `ingest_headers(event)` (`IngestHeaders` in Go) returns the headers an
  ingest publish must carry, alongside the `NATS_MSG_ID_HEADER` constant.

## [0.5.7] - 2026-08-29

### Added

- Line coverage is measured in CI on every pull request and shipped library
  and connector code holds an 85% floor: a change that lowers coverage fails
  the build. Binary entrypoints are scoped out of the measurement, being
  proven by the CI gates that run the real binaries. At introduction the SDK
  measures 92% and the connectors workspace 86%.
- The transport layer gains an integration suite against real sockets, files,
  directories and child processes: appends and rotation for the file tail,
  settled drops for the directory watch, respawn-on-exit for exec, reconnect
  for the TCP client, pushers for the TCP server, datagram framing for UDP,
  the health endpoint's counters, and the fail-closed TLS policy including
  every partial-configuration state.
- The Rust SDK is published to crates.io as `ajar-connector` on release, gated
  on the golden vectors, with crates.io Trusted Publishing so no long-lived
  credential exists in the repository. The crate carries its own copy of the
  vendored `event.proto`, held byte-identical to `vendor/contract` by the
  contract guard, so a published package builds standalone with no system
  protoc.

### Added
- `cargo-deny` runs on every pull request across all three workspaces:
  RUSTSEC advisories, a licence allow-list, duplicate-version warnings, and
  crates.io as the only permitted dependency source. Exceptions are recorded
  with their reasons in `deny.toml`.
- The Linux release tarballs include the demo publisher alongside the
  connectors and the sink, so the publish, verify, chain and audit loop runs
  from the artefacts alone on an air-gapped host.

### Fixed
- Releases now create a `go/vX.Y.Z` tag alongside the release tag. Go resolves
  a module in a subdirectory through a tag carrying the directory prefix, so
  this is what makes `go get .../go/ajarconnector@vX.Y.Z` resolve; `go/v0.5.6`
  is published for the current release.
- TLS certificate and key parsing moves from the unmaintained `rustls-pemfile`
  (RUSTSEC-2025-0134) onto `rustls-pki-types`. Yanked `chacha20` and `spin`
  versions are updated out of the lockfiles.

## [0.5.6] - 2026-08-22

### Added
- The AIS/NMEA connector decodes ARPA radar tracked targets (`$--TTM`) from the
  same feed: the radar picture beside the transponder picture, one connector,
  one config. Targets are geolocated from own-ship GGA/RMC fixes on the bus, or
  from a fixed `[sensor]` site for a shore-mounted radar; without an observer,
  or with a relative bearing, the measurement rides as metadata and no position
  is guessed. Targets are `mim:object` on the surface — a radar return is a
  detection, not a classification — with the radar's target number as the
  stable native identity.

### Added
- `ajar-generic-egress`: governed events out of Ajar, delivered to a consumer
  endpoint as JSON in the consumer's field names. Every payload is verified
  under Core's egress signature before it is mapped or delivered, with no off
  switch. The event id, the policy markings and the governance block are present
  in every delivered object regardless of mapping; unmapped governed content is
  delivered or refused, never silently dropped. Subscriptions are confined to
  `ajar.egress.` so the effector cue channel is structurally out of reach.
  Delivery is at-most-once on the live leg, bounded, with every loss counted.

## [0.5.5] - 2026-08-21

### Added
- `ajar-sink`, a development and evaluation sink: verifies each sealed event
  against its publisher's registered key, persists it, links every record into a
  hash chain, and proves the record afterwards with `audit`. Ships in the Linux
  release tarballs. A compose stack under `deploy/dev` runs the whole loop on
  one machine.
- The development sink can render each verified event as Cursor-on-Target onto
  ATAK's mesh SA multicast group, so a TAK client on the same network shows the
  live picture with no server and no setup. Off unless configured; events
  without a location are skipped rather than mapped at (0,0); the outgoing
  interface is pinnable because multicast on a multi-homed host otherwise leaves
  on the default route and fails silently. The README gains a five-minute
  demo section around it.
- C++ mapping validation against the vendored ontology: `ajar::validate()` over
  a declared mapping or a built event, and a `--check` flag on the connector
  template for CI. The same checks the Rust runtime applies at startup — unknown
  entity type, ungoverned attribute, value outside a controlled vocabulary, case
  slips answered with the correction — now reach embedders linking the SDK, from
  the release tarball, offline. Validation is advisory at the API level; refusing
  to start on faults is the embedder's decision.

### Changed
- The only key value in the repository is now the conformance seed the golden
  vectors publish. The demo stack mints a fresh keypair at startup and registers
  it through the sink's new `sources_dir`; dry-run modes across all four
  language examples mint an ephemeral throwaway key per run. CI scans the full
  git history with gitleaks on every pull request.

## [0.5.4] - 2026-08-20

### Fixed
- Connectors install a rustls crypto provider explicitly. rustls 0.23 selects one
  from crate features only while exactly one is compiled in, so a dependency
  pulling a second turned that into a failure before the first byte reached the
  network. The dependency graph is also reduced to one rustls and one provider
  with every feature enabled.

### Added
- A CI gate builds a connector image from the checkout, starts NATS with
  `verify_and_map` and a P-256 client certificate, and asserts the connector
  completed mTLS and published. The unit tests exercise the TLS policy without
  opening a socket, so they stayed green whether or not a shipped binary could
  complete a handshake.
- `vendor/contract/ontology.json`, hash-pinned beside `event.proto`. Connectors
  validate their declared mapping against it at startup: an unknown entity type,
  an attribute no ancestor of that type governs, or a value outside a controlled
  vocabulary stops the connector with a message naming the offender, rather than
  being discarded downstream without an error.
- `docs/mapping-to-mim.md`, which states what to map a feed to: the entity types,
  the governed attribute names and their units, the controlled vocabularies, and
  a worked example in C++ and Python.

### Changed
- The README leads with a contents table and four numbered setup paths, and the
  C++ guide with the four steps a partner takes in order.

### Added
- The Python SDK is published to PyPI as `ajar-connector` on release, gated on it
  reproducing the golden vectors first. Authentication is PyPI Trusted Publishing,
  so no API token exists in this repository to be stolen; artefacts carry signed
  SLSA provenance and PEP 740 attestations, matching the container images.
- `docs/embedding-python.md`, for partners linking the SDK into their own service
  rather than running one of our connectors.
- `scripts/check-versions.sh` holds every language manifest to the release
  version, run on each pull request and again before a tag can publish anything.

### Fixed
- The Python package version was `0.1.0`, five releases behind everything else,
  so publishing it would have shipped a version number that meant nothing. The
  C++ project declared no version at all; it now declares one.

### Added
- `--profile` on every connector prints the profile document the operator
  registers, derived from the config the connector already parses and the key it
  already holds, and exits before opening a transport. Onboarding previously
  asked a vendor to hand-write that document, or to write Rust to produce it.
  `allowed_entity_types` are prefixes, which is what lets an open-ended connector
  declare itself: `tak-cot` emits `["mim:", "x:cot:"]`, covering the unbounded
  `x:cot:<type>` fallback no enumeration could cover. Rate limits are omitted:
  they are the operator's policy, not the connector's to assert.

## [0.5.3] - 2026-08-19

### Fixed
- `synthetic-radar` now reads its signing seed from `AJAR_SIGNING_SEED`, the
  variable every connector template, the keygen script and the Helm chart already
  use. It previously read `AJAR_SEED_FILE`, so a chart-deployed instance silently
  fell back to the published dev seed and signed events with a test key. Without
  a seed it now refuses to publish rather than signing; the dev seed remains
  reachable under `--dry-run`, where nothing leaves the process.
- The Helm chart now renders the connector's TOML into a ConfigMap and passes its
  path as the container's first argument. Connectors on the shared runtime read
  their identity, transport and key path from that file, so the chart previously
  produced a pod that could not start.
- Install instructions across README, ONBOARDING, COMPATIBILITY and
  CONNECTOR_BRIEF pinned `v0.1.0`, five releases behind. They now pin the current
  release, and a guard fails the build when any documented pin drifts.

### Added
- The Helm chart is packaged and published to `oci://ghcr.io/promaka/charts` on
  release, versioned with the suite it deploys.
- `connector.name` resolves the image to the published connector of that name, so
  deploying a shipped connector no longer means knowing the registry path.
  `image.repository` still takes precedence for a connector you built yourself.
- Release binaries for `x86_64` and `aarch64` Linux, attached to the release with
  SHA-256 sums, for evaluators and air-gapped sites that cannot pull images.

## [0.5.2] - 2026-08-18

### Added
- Published container images for the ASTERIX (`ajar-asterix`) and TAK/CoT
  (`ajar-tak-cot`) ingress connectors, built for `linux/amd64` and `linux/arm64`
  alongside the existing five.

## [0.5.1] - 2026-08-15

### Changed
- The GitHub release is now created by CI once every image it refers to has been
  pushed, rather than by hand beforehand. A failed image build leaves no release
  instead of a half-built one, and a tag with no matching `CHANGELOG.md` section
  fails rather than publishing empty notes.

## [0.5.0] - 2026-08-07

### Added
- **STANAG 4586** (NATO UAS Control) telemetry-ingest connector
  (`ajar-stanag4586`) — ingests the Data Link Interface (DLI) vehicle-state reports
  that `ajar-mavlink` complements for small/commercial UAS. (4586 spans UCS control
  Levels of Interoperability 1–5; this connector ingests telemetry, it does not
  command vehicles.) Parses the fixed-field big-endian message wrapper (validating
  each message's checksum fail-closed and bounds-checking a multi-message datagram),
  and decodes Message #101 Inertial States into a canonical track: WGS-84 position
  from the radian lat/lon, ground speed and course from the North/East/Down velocity
  vector, climb-positive vertical rate, and heading (from yaw) kept distinct from
  course. The vehicle id becomes `source_uid`; the raw message is sealed verbatim.
  The message model is implemented from the public NATO UNCLASSIFIED STANAG 4586
  Edition 2 field tables; an open reference implementation was consulted only to
  disambiguate the wrapper length — no code was copied (it is GPL-licensed) and its
  native-endian packing was not followed.

## [0.4.0] - 2026-08-06

### Added
- **STANAG 4676** (NATO ISR Tracking Standard, AEDP-12 Edition B) ingress
  connector (`ajar-stanag4676`) — the fused **track layer** above raw ISR
  detections, complementing `ajar-gmti`. Decodes `nitsRoot` track messages into one
  canonical event per track point: the Base64-encoded track UUID becomes
  `source_uid`; WGS-84 `<dynamics>` position yields the fix, with ground speed and
  course derived from the native degrees-per-second velocity vector; point time is
  reconstructed from `baseTime + relTime × relTimeIncrement`; segment status maps to
  new/update/coast/drop; STANAG 1241 identity drives affiliation (conservatively);
  and the STANAG 4774 confidentiality label rides as the event's policy tag. Matches
  on local element names so any namespace prefix decodes identically. The field
  model is cross-checked against the `bradh/jim` Edition-B reference implementation.

## [0.3.0] - 2026-08-06

### Added
- ASTERIX **CAT048** (monoradar target reports) and **CAT062** (SDPS system
  tracks), extending the ASTERIX connector from CAT021 alone to the full air
  picture: cooperative (CAT021), primary radar (CAT048), and the fused recognised
  track (CAT062). CAT048 reports are range/azimuth relative to the radar and are
  forward-geolocated against a configured `[sensor]` site; CAT062 carries WGS-84
  position and fused kinematics directly. Field layouts cross-checked against the
  python-asterix and Wireshark reference decoders.
- `[sensor]` config (`lat` / `lon` / `alt_m`) for connectors that report
  sensor-relative positions (used by ASTERIX CAT048 geolocation).

### Changed
- The ASTERIX decoder is now a category-generic FSPEC/UAP engine with a recursive
  length model for compound items (I048/130, I062/380, and friends), so adding a
  category is a UAP table plus a small decoder rather than new parsing logic.
  CAT021 behaviour is unchanged.


## [0.2.1] - 2026-08-05

### Fixed
- Align `ed25519-dalek` across the SDK and connector workspaces (both 3.x). A
  dependency bump had moved the SDK to 3.0 while the connectors stayed at 2.x, so a
  fresh-resolve build (the release image) pulled two incompatible majors and the
  `SigningKey` types no longer matched.

### Changed
- CI now builds, lints, and tests the `rust/connectors` workspace on every change
  (it previously built only the SDK and `examples` workspaces), so a connector
  break can no longer reach a release image undetected.
- Dependabot now tracks all three cargo workspaces (`rust`, `rust/connectors`,
  `rust/examples`) so dependency bumps stay aligned across them.


## [0.2.0] - 2026-08-05

### Added
- **Raw-payload losslessness.** Every inbound connector seals the raw wire frame(s)
  that produced an event verbatim into the signed `Event.payload`, so a field the
  parser does not yet map is never lost. Correlating connectors (`adsb`, `mavlink`,
  `ais-nmea`) carry non-emitting frames forward per entity into the next event they
  contribute to — bounded (drop-oldest over cap), with a `payload_truncated` marker
  and a `connector_dropped_carryforward_total` metric.
- `ajar-klv` connector — STANAG 4609 / MISB ST 0601 (KLV) UAS motion-imagery
  metadata. Decodes the platform tags, validates the ST 0601 checksum fail-closed,
  and seals the whole raw KLV set into the payload. The reference tag-length-value
  binary connector.
- `ajar-gmti` connector — STANAG 4607 (NATO GMTI) ground moving-target radar.
  Decodes the Dwell segment via its existence mask (sensor geometry, dwell area,
  per-target position and radial velocity), one event per detection, with the raw
  dwell segment sealed in the payload. `source_uid` is unique per detection (GMTI
  carries no persistent track id). The reference existence-mask / segmented-packet
  binary connector.
- `AGENTS.md` — a connector-authoring spec (the `FrameParser` contract, the
  losslessness / canonical-units / `source_uid` rules, which connector to copy, and
  the verify steps) so a connector for a new format can be added, by a person or a
  coding agent, by following one document.

### Changed
- **Canonical units (ADR-0019).** Speeds normalise to m/s, vertical rate to m/s,
  altitude to metres, with the native value kept in metadata (`speed_kn`,
  `vertical_rate_ftmin`, `altitude_ft`). Every decoded field is emitted as an
  attribute and Core's signed ontology governs which are kept, so the per-connector
  `governed_attributes` / Tactical mechanism is removed. `ATTRIBUTES.md` now points
  at Core's ontology manifest rather than restating it.
- Connector images cross-compile arm64 (`aarch64-unknown-linux-gnu`) on the native
  amd64 runner instead of emulating under QEMU, so arm64 (AWS Graviton, Raspberry
  Pi) builds at native speed.

### Fixed
- **AIS multi-fragment reassembly** is keyed on `(talker, channel, seq)`, not the
  sequential message id alone. An interleaved multipart message from another vessel
  can no longer splice its fragment into another vessel's reassembly — and, with the
  raw now sealed into a signed event, into its provenance record. Orphaned partials
  are discarded on a TTL sweep so a lost fragment cannot be completed later by an
  unrelated vessel.
- **MAVLink** logs each system id on first sight, and the example config documents
  the unique-`SYSID_THISMAV` requirement, so two vehicles that both kept the
  autopilot default (sysid 1) are visible to the operator rather than silently
  merged into one track.

## [0.1.0] - 2026-06-24

### Added
- Connector SDKs in Rust, Go, Python, and C++ that build, canonically encode
  (deterministic protobuf), and seal (Ed25519) events. All four are
  byte-compatible, proven by the shared golden vectors in
  `vendor/contract/vectors.json`.
- A minimal copy-me `connector-template` for each language: change two marked
  spots (the record shape and the mapping) and run.
- A per-language conformance gate proving byte-identity with `contract-v1`.
- mTLS to NATS in the templates via `AJAR_TLS_CA` / `AJAR_TLS_CERT` /
  `AJAR_TLS_KEY`, with a plaintext fallback for local development.
- Connector resilience: malformed records are logged and skipped, publish errors
  are non-fatal with automatic reconnect, and an optional `/healthz` + `/metrics`
  endpoint via `AJAR_HEALTH_ADDR`.
- A reference Dockerfile and Helm chart for deploying a connector, including
  liveness/readiness probes and a digest/pinned-tag requirement.
- Documentation: `ONBOARDING.md`, `HOW_IT_WORKS.md`, `COMPATIBILITY.md`,
  `CONNECTOR_BRIEF.md`, and `SECURITY.md`.

[Unreleased]: https://github.com/promaka/ajar-connectors/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/promaka/ajar-connectors/releases/tag/v0.1.0
