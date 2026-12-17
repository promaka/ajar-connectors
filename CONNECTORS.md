<!-- SPDX-License-Identifier: Apache-2.0 -->
# Connector catalogue

Every connector turns one native feed into signed, canonical Ajar events. The raw
frame is sealed verbatim with the connector's Ed25519 key, positions and kinematics
are normalised to canonical units, and native identifiers are preserved. Every
field is sent as an attribute and Core sorts them: it governs the ones the site's
ontology declares and keeps the rest as metadata
([ATTRIBUTES.md](rust/connectors/ATTRIBUTES.md)).

Pick by the wire format your equipment speaks rather than by its make. A radar and a
ground station from different vendors that both emit ASTERIX use the same connector.

Transport is configuration. Any connector reads from whatever delivers its bytes,
chosen in the `[transport]` block of its config: UDP multicast, TCP, an HTTP endpoint
receiving webhook deliveries, a WebSocket feed, serial, a tailed file, a watched
directory, stdin, an exec'd CLI, MQTT or an HTTP poll. A system that
outputs ASTERIX over UDP multicast and one that sends it over a TCP stream use the
same connector with a different four-line transport section.

## Overview

Each package is versioned and released on its own. Its latest version below links
to its GitHub release (notes, tarball, checksums); its image is
`ghcr.io/promaka/<image>:<version>`. Any version that emits contract `v1` works
with a Core that accepts `v1`.

| Package | Feed or role | Latest | Image |
|---|---|---|---|
| [`ajar-asterix`](rust/connectors/asterix) | Air: EUROCONTROL ASTERIX | [0.7.0](https://github.com/promaka/ajar-connectors/releases/tag/asterix-v0.7.0) | `ajar-connector-asterix` |
| [`ajar-adsb`](rust/connectors/adsb) | Air: ADS-B, SBS-1 / BaseStation | [0.7.0](https://github.com/promaka/ajar-connectors/releases/tag/adsb-v0.7.0) | `ajar-connector-adsb` |
| [`ajar-ais-nmea`](rust/connectors/ais-nmea) | Maritime: AIS over NMEA 0183 | [0.7.0](https://github.com/promaka/ajar-connectors/releases/tag/ais-nmea-v0.7.0) | `ajar-connector-ais-nmea` |
| [`ajar-gmti`](rust/connectors/gmti) | Land: STANAG 4607 GMTI | [0.7.0](https://github.com/promaka/ajar-connectors/releases/tag/gmti-v0.7.0) | `ajar-connector-gmti` |
| [`ajar-klv`](rust/connectors/klv) | ISR: STANAG 4609 / MISB ST 0601 | [0.7.0](https://github.com/promaka/ajar-connectors/releases/tag/klv-v0.7.0) | `ajar-connector-klv` |
| [`ajar-stanag4676`](rust/connectors/stanag4676) | ISR: STANAG 4676 tracking | [0.7.0](https://github.com/promaka/ajar-connectors/releases/tag/stanag4676-v0.7.0) | `ajar-connector-stanag4676` |
| [`ajar-mavlink`](rust/connectors/mavlink) | Unmanned: MAVLink | [0.7.0](https://github.com/promaka/ajar-connectors/releases/tag/mavlink-v0.7.0) | `ajar-connector-mavlink` |
| [`ajar-stanag4586`](rust/connectors/stanag4586) | Unmanned: STANAG 4586 UAS control | [0.7.0](https://github.com/promaka/ajar-connectors/releases/tag/stanag4586-v0.7.0) | `ajar-connector-stanag4586` |
| [`ajar-sapient`](rust/connectors/sapient) | Counter-UAS: SAPIENT ingress | [0.7.0](https://github.com/promaka/ajar-connectors/releases/tag/sapient-v0.7.0) | `ajar-connector-sapient` |
| [`ajar-sapient-egress`](rust/connectors/sapient-egress) | Counter-UAS: SAPIENT egress | [0.6.7](https://github.com/promaka/ajar-connectors/releases/tag/sapient-egress-v0.6.7) | `ajar-connector-sapient-egress` |
| [`ajar-tak-cot`](rust/connectors/tak-cot) | C2: TAK / Cursor-on-Target ingress | [0.7.0](https://github.com/promaka/ajar-connectors/releases/tag/tak-cot-v0.7.0) | `ajar-connector-tak-cot` |
| [`ajar-tak-egress`](rust/connectors/tak-egress) | C2: CoT egress to a TAK Server | [0.6.7](https://github.com/promaka/ajar-connectors/releases/tag/tak-egress-v0.6.7) | `ajar-connector-tak-egress` |
| [`ajar-generic`](rust/connectors/generic) | Any JSON, CSV or NMEA-like feed, by config | [0.8.0](https://github.com/promaka/ajar-connectors/releases/tag/generic-v0.8.0) | `ajar-connector-generic` |
| [`ajar-generic-egress`](rust/connectors/generic-egress) | Governed events out as JSON over HTTP | [0.7.0](https://github.com/promaka/ajar-connectors/releases/tag/generic-egress-v0.7.0) | `ajar-connector-generic-egress` |
| [`ajar-feed-synthetic`](rust/connectors/feed-synthetic) | Test feed: one scenario on every wire format | [0.7.0](https://github.com/promaka/ajar-connectors/releases/tag/feed-synthetic-v0.7.0) | `ajar-connector-feed-synthetic` |
| [`synthetic-radar`](rust/examples/synthetic-radar) | Test feed: synthetic air tracks | [0.6.7](https://github.com/promaka/ajar-connectors/releases/tag/synthetic-radar-v0.6.7) | `ajar-connector-synthetic-radar` |
| [`ajar-connectors`](rust/connectors/cli) | Tool: install, enrol and run connectors on a machine | [0.7.0](https://github.com/promaka/ajar-connectors/releases/tag/connectors-v0.7.0) | tarball only |
| [connector chart](deploy/helm/connector) | Helm chart for any connector | [0.6.6](https://github.com/promaka/ajar-connectors/releases/tag/chart-v0.6.6) | `charts/connector` (OCI) |

## Air

### `ajar-asterix` (EUROCONTROL ASTERIX, CAT010 / CAT021 / CAT034 / CAT048 / CAT062)

The surveillance picture, air and surface: cooperative traffic from ADS-B ground
stations (CAT021), primary and secondary radar returns (CAT048), surface movement
reports (CAT010: airport surface radars and multilateration, and the sea-surface
output of coastal and naval surveillance radars), the fused recognised track from
an SDPS (CAT062), and the radar's own service messages (CAT034). Primary and
secondary surveillance radars (PSR, SSR, Mode S), air-defence and coastal radars
from Thales, Indra, Leonardo, Hensoldt, Terma and others emit it, as does NATO
ACCS. CAT048 and CAT010 reports carry range and azimuth (or x/y offsets) relative
to the radar, so set the radar's position in `[sensor]` to geolocate them. A
bare CAT010 plot is a return, not an identification, so it is published as an
untyped object in the domain the operator states: `[entity_map] cat010_domain =
"SURFACE"` for a coastal radar, `"LAND"` for an airport feed. A typed class
follows when the report identifies the target (a Mode S address, a vehicle
fleet code), or when the operator forces one with `cat010`.
CAT034 makes the radar itself part of the governed picture: its status (NOGO,
overloads, rotation period, position) is published once per antenna rotation as
a signed `mim:sensor` heartbeat, and jamming strobes are published as they
happen, so a radar going quiet or being jammed is a verifiable event rather than
a gap. Usually arrives as UDP multicast on the surveillance LAN, or on the
combat system's DDS bus (`kind = "dds"`).

### `ajar-adsb` (ADS-B, SBS-1 / BaseStation)

Cooperative air traffic from an ADS-B receiver. Covers the BaseStation format on
port 30003, as produced by `dump1090` and `readsb`, RTL-SDR setups, Kinetic and
FlightAware SBS-1 hardware, and OpenSky feeders. Connect over TCP to the receiver,
or tail its output file.

## Maritime

### `ais-nmea` (AIS over NMEA 0183)

The maritime surface picture. Class A and Class B shipborne transponders, coastal
AIS base stations and VTS installations, receivers from em-trak, Comar, SRT and
dAISy, and the aggregators that re-emit their sentences. Usually a TCP client to an
aggregator; serial or UDP when reading a receiver directly.

## Land and ground

### `ajar-gmti` (STANAG 4607, NATO GMTI)

Ground moving-target radar, as raw un-associated detections rather than tracks.
Fielded on airborne and ground GMTI platforms including E-8 JSTARS, ASTOR and
Sentinel, Reaper and Predator carrying a GMTI payload, and Global Hawk MP-RTIP, plus
any 4607-compliant ground station or exploitation system. Reads a directory of
captures, or a live TCP or UDP feed of 4607 packets.

## ISR

### `ajar-klv` (STANAG 4609 / MISB ST 0601)

The metadata embedded alongside full-motion video: platform and sensor position,
slant range, frame time. Produced by UAS EO/IR turrets such as the L3Harris WESCAM
MX series and Teledyne FLIR gimbals, by MISB-compliant FMV from Predator, Reaper and
ScanEagle-class platforms, and by video-management systems carrying KLV in an MPEG-TS
stream. Point it at extracted KLV over UDP or file, or exec a TS demuxer.

### `ajar-stanag4676` (STANAG 4676, NATO ISR Tracking, AEDP-12 Ed B)

Fused ISR tracks: recognised objects with an identity that persists across
observations. It sits above `ajar-gmti`, which gives you the raw detections, and
complements the video metadata from `ajar-klv`. Emitted by ISR exploitation and
tracking systems, by GMTI and motion-imagery trackers, and by ground stations
producing NITS `nitsRoot` messages. TCP with length-delimited framing, or file.

## Unmanned systems

### `ajar-mavlink` (MAVLink)

Telemetry from small and commercial-derived UAS. PX4 and ArduPilot autopilots on
Pixhawk and Cube flight controllers, ground stations including QGroundControl and
Mission Planner, and the many COTS drones built on those stacks. UDP, or serial over
a radio link.

### `ajar-stanag4586` (STANAG 4586, NATO UAS Control)

Telemetry from the larger military UAS that speak the NATO UAS-control Data Link
Interface. Fielded on tactical and MALE platforms such as Gray Eagle, RQ-7 Shadow,
MQ-8 Fire Scout and Watchkeeper, and on their vehicle-specific modules. This
connector ingests vehicle state; it does not command aircraft. UDP between the VSM
and the control system.

## Counter-UAS

### `ajar-sapient` (SAPIENT, BSI Flex 335)

The UK MOD interface between autonomous sensor edge nodes and a fusion node,
the backbone of counter-UAS installations: radars, cameras, passive RF and
acoustic nodes register with a fusion node and report detections, tracks,
status and alerts as protobuf with a length prefix over TCP. The connector is
either the fusion node's message handler, with the edge nodes pointed at it,
or a listener on a fusion node's output or a capture. Each report becomes an
event under the `sapient:` types, an operator-registered fragment shipped
beside the binary, geolocated against the reporting node where the report is
range and bearing. Spec and schema are public; the connector is built against
BSI Flex 335 v2.0.

### `ajar-sapient-egress` (SAPIENT, BSI Flex 335, egress)

The other direction: Ajar registers with the customer's fusion node as one more
SAPIENT sensor node and carries governed events to it as detection reports,
so feeds SAPIENT never had, a MAVLink drone, ADS-B, AIS, a radar's ASTERIX,
arrive on the fusion node as tracks from a node called Ajar. It reports status
on the cadence it declared, refuses tasks, buffers while the fusion node is
unreachable and re-registers on reconnection. Only what Core's policy released
reaches the fusion node, verified under the egress key first.

## Command and control

### `ajar-tak-cot` (TAK / Cursor-on-Target, ingress)

The tactical-edge situational-awareness picture: friendly positions, markers and
reports from end-user devices. ATAK, WinTAK and iTAK clients, TAK Server, FreeTAK,
and the many tactical apps and gateways that emit CoT XML. UDP multicast is the
usual SA broadcast; TCP where a server pushes to you.

### `ajar-tak-egress` (CoT egress relay, output)

The reverse direction. Relays governed, provenance-checked tracks back out to a TAK
Server so ATAK users see the fused picture. This is an egress relay rather than an
ingest connector, and it connects over TLS to the server's streaming input. With
no TAK Server, it sends the same events onto ATAK's mesh multicast group instead,
so every TAK client on one network shows the picture with nothing enrolled.

## Conformance and commissioning

### `ajar-feed-synthetic` (one fixture, seven sensors)

A synthetic multi-sensor source for conformance and commissioning: a fusion
consumer builds against it before any equipment arrives, and a site
commissions its connectors against it before real feeds are switched in.
Every sensor is read by a real connector on its real wire format; only the
thing plugged into each connector's input is synthesised, so replacing a
generator with actual equipment changes nothing else. The seven render one
fixture in the Solent approaches: a container ship seen by AIS and by the
coastal radar, an airliner seen by ADS-B and by the radar's system track, a
navigation radar on the ship intercepted by an ESM receiver, an uncrewed
aircraft on MAVLink and, by range and bearing, on a counter-UAS radar
speaking SAPIENT, and a shore party on CoT. The same object seen twice gives
a fusion consumer association work with a known answer.

Each sensor emits only what that sensor carries: AIS has an identity and no
accuracy, the radar plot has accuracy and no identity, CoT has an identity and
no kinematics, the ESM intercept has a bearing and no position. The times on
the wire lag by each sensor's latency. CoT, ESM and SAPIENT events take their
timestamp from the wire; the radar, AIS, ADS-B and MAVLink connectors stamp the
time of receipt. Cadences are the protocols' own: the AIS
static report every six minutes per ITU-R M.1371 (shorten it for a
commissioning run with `--ais-static-every`), the radar heartbeat once per
rotation. The ESM intercept carries the full contract revision 4 emitter
fingerprint and names both the platform it sits on and the receiver that heard
it. Every object runs a racetrack, so the fixture is bounded and holds for as
long as the feed runs.

Each generator is proven against the decoder that reads it, in the same
workspace, so the two cannot drift apart without a test failing. `--dry-run`
prints what would go on the wire and opens nothing; `--ticks N` stops it after
N ticks.

```
ajar-feed-synthetic all --bind 192.0.2.10     # every sensor on one interface
ajar-feed-synthetic asterix ais               # a subset
```

| sensor | wire | read by |
|---|---|---|
| radar | ASTERIX CAT034 + CAT010 + CAT062 on multicast 232.1.1.1:8600 | `ajar-asterix` |
| AIS | `!AIVDM` type 1 and 5 on TCP 30160 | `ais-nmea` |
| ADS-B | SBS-1 on TCP 30003 | `ajar-adsb` |
| MAVLink | v1 frames to UDP 14550 | `ajar-mavlink` |
| CoT | XML on multicast 239.2.3.1:6969 | `ajar-tak-cot` |
| ESM | JSON lines on TCP 30155 | `ajar-generic` with `esm-synthetic.example.toml` |
| SAPIENT | BSI Flex 335 framed protobuf on TCP 30335: registration, status, UAV track | `ajar-sapient` in the `subscriber` role |

Every connector reading this feed carries `[marking] caveats = ["EXERCISE"]`,
so each track says what it is inside its signature wherever it goes; the
operator's profile gating decides whether it is ever started.

## Anything else

### `ajar-generic` (config-driven JSON, CSV and NMEA-like)

Any feed without a dedicated connector, mapped to canonical events in configuration
rather than in code. Suits vendor REST and JSON APIs, national C2 exports, IoT and
sensor buses, and scheduled CSV drops: anything emitting line-delimited JSON, CSV or
a simple record format. Nested JSON is reached with JSON pointers, and a feed's own
codes are translated by value tables. Runs on an HTTP poll (GET or POST, with OAuth
client credentials), MQTT, a watched directory, a tailed file, stdin or exec.

## Choosing quickly

| If your system outputs | Use |
|---|---|
| Air or surface surveillance radar, radar health, or SDPS tracks | `ajar-asterix` |
| ADS-B receiver lines (BaseStation) | `ajar-adsb` |
| AIS / NMEA sentences | `ais-nmea` |
| GMTI radar (STANAG 4607) | `ajar-gmti` |
| FMV metadata (KLV / MISB 0601) | `ajar-klv` |
| ISR tracks (STANAG 4676) | `ajar-stanag4676` |
| Small or commercial drone telemetry (MAVLink) | `ajar-mavlink` |
| Military UAS telemetry (STANAG 4586) | `ajar-stanag4586` |
| Counter-UAS sensors or a fusion node (SAPIENT, BSI Flex 335) | `ajar-sapient` |
| A SAPIENT fusion node that should see Ajar's tracks | `ajar-sapient-egress` |
| TAK / CoT | `ajar-tak-cot` inbound, `ajar-tak-egress` outbound |
| Modern JSON or CSV with no dedicated connector | `ajar-generic` |

Don't see your format? If it is a released and testable standard it may be a
candidate; [FEASIBILITY.md](FEASIBILITY.md) sets out how we decide what to build and
what we deliberately leave alone. If it is a modern JSON or CSV feed, `ajar-generic`
most likely covers it today with a configuration change.
## generic-egress

Governed events out of Ajar as consumer-shaped JSON over HTTP. Verifies Core's
egress signature before every delivery, renames fields to the consumer's names
without being able to remove identity or markings, and refuses the effector cue
channel structurally. The egress counterpart of the generic ingress connector:
integration by mapping, not code.

