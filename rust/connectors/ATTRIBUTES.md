<!-- SPDX-License-Identifier: Apache-2.0 -->
# Attributes: what connectors emit, and where the schema lives

## The ontology is authoritative — this file is not

The governed attribute set — canonical **names, units, and bounds** — is defined by
**Core's signed ontology manifest**, not by this document. A hand-maintained copy
here would drift the moment Core bumps the ontology, and the people most likely to
act on a stale copy (operators writing `generic` mappings) are exactly the ones we
must not mislead.

Dump the current, authoritative set from Core:

```sh
ajar export-ontology ontology.json
```

That manifest is the single source of truth for which keys are governed and in
what unit and bounds. Everything below is *connector behaviour*, which is stable
and independent of any particular ontology version.

## How a connector emits

A connector does not decide what is valuable:

1. **Raw frame → `Event.payload`, verbatim.** Nothing the parser does not yet map
   is lost; a future ontology can re-extract from the stored raw. (For connectors
   that correlate across frames, the payload carries every contributing frame; if a
   bounded buffer overflowed, the event is marked `payload_truncated`.)
2. **Every decoded field → an attribute, and Core sorts them.** A connector
   sends no metadata and does not consult the ontology. Core keeps an attribute
   governed when the site's ontology declares it on the event's entity type and
   the value is valid, and **moves any other into metadata**, where it is kept
   and signed but invisible to policy. The event is accepted either way. So a
   field the ontology has not declared is not lost, and a later ontology
   revision governs it with no connector release.
3. **Names are stable.** A declared field uses the ontology's exact name and
   unit. An undeclared one has a snake_case name that does not change between
   releases (`rate_of_turn`, `imo`), so the ontology can later declare it under
   that name.
4. **Native identifiers** (CoT uid, MMSI, ICAO, MAVLink sysid, ASTERIX track) ride
   as the `source_uid` attribute, never the event id (always a fresh UUIDv7).
   Confidence is the event's first-class `confidence` field.
5. **An event stays inside Core's limits.** At most 64 fields and 4,096 bytes
   in a value, so that an event a site accepts is also accepted when the site
   relays it. The shared runtime drops an event over either limit, logs why and
   counts it in `connector_over_limit_total`. The raw frame is not affected.

What Core still refuses is an event that is itself invalid: an `entity_type`
the ontology does not have, or a type that requires a location arriving
without one. The shared runtime logs an unknown entity type once.

## Units are the connector's job — and the trap to avoid

Governed attributes are declared in **specific units**. A value in the wrong unit
usually still passes bounds validation and is then **silently wrong**: knots into an
m/s `speed` is off by ~1.94×; feet/minute into an m/s `vertical_rate` by ~197×; and
feet into the metres `GeoPoint` altitude is unvalidated entirely. So each connector:

- **normalises to the declared unit** (speeds → m/s, vertical rate → m/s, altitude →
  metres, …), and
- **keeps the native value as its own attribute, named for its unit** — `speed_kn`,
  `vertical_rate_ftmin`, `altitude_ft` — per ADR-0019, so nothing is lost and the
  conversion is auditable.

## A domain is not a classification

`entity_type` says what a thing *is*. Many feeds only report which environment it
is in, which is a different and weaker statement: STANAG 4676's `LAND` means
"somewhere on the ground", not "a vehicle". Mapping that to a specific type would
assert something the source never said, and a fabricated classification reaches an
operator looking exactly as authoritative as a real one.

So: **when a source reports a domain rather than a classification, emit
`mim:object`.** Use a specific type only when the source actually identified the
thing. `mim:object` says "something is here, unclassified", which is true, and the
domain still rides as an attribute so nothing is lost.

This is why GMTI emits `mim:object` — it produces moving-target detections with no
classification at all — and why a `LAND` track from STANAG 4676 does too.

Note also that MIM 5.3 has no uncrewed-aircraft class. A UAS is `mim:aircraft`:
the airframe is the thing, and crewing is a property of it.

### `environment` is an Ajar extension, not MIM

`environment` is a closed set that Core governs, and it drives the CoT battle
dimension:

| `environment` | CoT dimension |
|---|---|
| `AIR` | `A` |
| `LAND` | `G` |
| `SURFACE` | `S` |
| `SUBSURFACE` | `U` |
| `SPACE` | `P` |
| `UNKNOWN`, or anything else | `X` |

No function suffix is emitted with it, because a suffix draws a specific platform
symbol and that is the assertion nobody made. So an air contact of unknown type
renders as `a-u-A`, in the air dimension and unidentified, rather than a bare
`a-u-X`. Being honest about what the source did not say costs nothing on the map.

**It is an Ajar extension.** MIM 5.3 has no domain concept at all —
`EnvironmentalActionCategoryCode` and `EstablishmentEnvironmentConditionCode` are
unrelated things. It was declared deliberately and is marked as an extension in
the seed. Do not assume it is MIP vocabulary, and do not expect a MIM class to
correspond to it.

The values are exact case and the set is closed, so a connector must normalise
rather than pass a wire value through. STANAG 4676 is the live example: STANAG
1241 spells it `SUB-SURFACE` with a hyphen, and its enums are extensible, so both
the hyphen and any unrecognised token are mapped before emission. A connector that
forwarded the wire value would have it moved to metadata, and its tracks would lose
their battle dimension without anything appearing to fail.

## Marking rides as policy tags, and the operator sets it

Classification is not an attribute. It travels in the event's policy tags, in
the form Core's policy engine reads: `class:<level>` with the level one of
`unclassified`, `restricted`, `confidential`, `secret` or `top-secret`;
`rel:<PARTY>` per releasability; `policy:<ID>` for whose scheme the level is
in; `caveat:<X>` per handling caveat. Anything else in the tags is ignored,
which is why a raw wire string such as `NATO SECRET` produced no label.

Two sources set them. The `[marking]` block in every connector's config is the
operator's assertion about the feed, stamped by the shared runtime on every
event before sealing, the same way `default_hostility` asserts friend or foe
for feeds that carry none. And a wire format that carries its own label is
normalised: STANAG 4676's `NATO SECRET` becomes `class:secret` and
`policy:NATO`, with the raw string kept as `nits_classification`. The two combine as a
floor: the wire can raise the level the operator set, never lower it.

## Attributes are governed per type, and not inherited

The ontology lists every attribute a type allows, including the ones it shares
with its parent, and Core looks each attribute up on the event's own entity
type. So the narrowing in that list is deliberate and enforced: `mim:sensor`
has no `speed` although its parent `mim:equipment` does, and `environment` is
governed on `mim:object` alone, because a typed class already implies its
domain. Set an attribute on a type that does not declare it and Core moves it
to metadata.

The consequence for a connector author: emit `mim:object` with `environment`
when all you have is a domain, and a typed class when something in the report
identifies the target.

## Identity and uncertainty are governed, from contract revision 3

Two things the ontology declares on every concrete type, so a consumer can use them without knowing
which connector produced the event:

- **`alt_id` and `alt_id_standard`**: the producer's native identifier for the
  thing observed, and the standard that minted it. `alt_id_standard` is a
  controlled vocabulary (MIM 5.3's own codes plus `ASTERIX`, `STANAG4676`,
  `CoT`, `ICAO24`). What each connector emits: ADS-B and ASTERIX Mode S reports
  the ICAO 24-bit address under `ICAO24`; ASTERIX primary and system tracks the
  track number under `ASTERIX`; AIS the MMSI
  under `AIS`, in its canonical nine digits; MAVLink the system id under
  `MAVLink`; STANAG 4676 the track UUID under `STANAG4676`; CoT the event uid
  under `CoT`. ASTERIX track numbers are scoped by category and SAC/SIC
  (`62:25:10:4095`) because a site can emit the same number in two categories.
  `source_uid` is emitted beside it. STANAG 4586 vehicle ids are `source_uid`
  alone until the vocabulary has a code for them.
- **`position_accuracy_h_m`, `position_accuracy_v_m`, `speed_accuracy`,
  `angle_accuracy`**: uncertainty in metres, metres, m/s and degrees. Emitted
  only when the wire states it in those units: ASTERIX CAT010 deviation of
  position and CAT062 estimated accuracies, and MAVLink 2's GPS_RAW_INT
  extensions, and only on the event whose fix stated it. A per-axis one-sigma
  pair is published as its root sum square (DRMS), with the axes emitted as
  `position_sd_x_m` and `position_sd_y_m`; a receiver's single
  horizontal figure is passed through as given. A unitless quality figure such
  as NMEA HDOP is not turned into metres; it stays where it was.

## `hostility` is a controlled vocabulary, and the case is exact

`hostility` carries MIM 5.3 `HostilityCodeType`, and only these values:

```
Friend  AssumedFriend  Hostile  AssumedHostile  Suspect
Neutral  AssumedNeutral  Involved  AssumedInvolved
Pending  Unknown  Faker  Joker
```

Not `friendly`, not `FRIEND`. This is the attribute where a mistake is hardest to
notice, because an unrecognised value is not refused. The event is accepted,
the field is moved to metadata, and the deployment looks healthy while the map
loses its friend-or-foe colouring. After changing
anything here, check `ajar_attributes_quarantined_total{attribute="hostility"}`
reads zero. That metric holds at most 32 distinct attribute names and overflows
the rest into `other`, so if the `hostility` series is absent rather than zero,
check `other` before concluding it is clean.

`Faker` and `Joker` are exercise codes, a friendly simulating hostile and a track
playing suspect. A connector with an exercise mode should emit those rather than
`Hostile`, so a trial never reaches an operator as a real threat.

Note this is *not* MIM's `affiliation`, which means nationality and ethnicity.

`heading` and `course` are **distinct**: `heading` is where the platform points,
`course` is its track over the ground. CoT `<track course>` and a GPS course map to
`course`; a MAVLink `hdg` maps to `heading`. Do not cross them — it misdraws the
direction tick.

## Per-connector notes

The specific keys a connector currently emits live in that connector's `src` and
README; whether a given key is *governed* is answered by the manifest above, not
restated here. In brief: `tak-cot`, `ais-nmea`, `mavlink`, `asterix`, and `adsb`
decode a standard's position and tactical fields; `generic` emits exactly what its
`[mapping]` block names — so a `generic` operator must use the manifest's canonical
names and units (e.g. `speed` in m/s, `frequency_hz` in Hz), or Core moves the
value to metadata, ungoverned.
