<!-- SPDX-License-Identifier: Apache-2.0 -->
# ajar-klv: STANAG 4609 / MISB ST 0601 (KLV) ingress

Ingress for the MISB ST 0601 **UAS Datalink Local Set**, the KLV
(Key-Length-Value, SMPTE 336M) metadata that full-motion-imagery platforms
such as UAS, ISR pods and gimbals emit under STANAG 4609. Each set with a
sensor position becomes one signed canonical Ajar event. It is the worked
example of a tag-length-value binary format (see
[`AGENTS.md`](../../../AGENTS.md)).

## Input

One UAS Local Set per frame: the 16-byte ST 0601 Universal Label, a BER
length, then BER-OID tagged items. The last two bytes of the set are the
ST 0601 16-bit checksum (tag 1), computed over every byte before them. Bytes
after the set's declared length are ignored.

Decoded tags:

| Tag | Field |
|----:|-------|
| 2 | Precision Time Stamp |
| 3 | Mission ID |
| 4 | Platform Tail Number |
| 5 | Platform Heading Angle |
| 6 | Platform Pitch Angle |
| 7 | Platform Roll Angle |
| 10 | Platform Designation |
| 13, 14 | Sensor Latitude, Longitude |
| 15 | Sensor True Altitude |
| 16, 17 | Sensor Horizontal, Vertical Field of View |
| 18, 19, 20 | Sensor Relative Azimuth, Elevation, Roll |
| 21 | Slant Range |
| 22 | Target Width |
| 23, 24, 25 | Frame Center Latitude, Longitude, Elevation |
| 65 | UAS LS Version Number |

Every other tag is skipped and stays in the payload.

Transports: `udp` with one set per datagram, as in the example config, or a
stream transport such as `tcp-server` with `framing = "length-delimited"`.

The input is extracted KLV, not an MPEG-TS stream. See
[CONNECTORS.md](../../../CONNECTORS.md#ajar-klv-stanag-4609--misb-st-0601) for
how to extract it.

## Output

Entity type `mim:aircraft`, one event per set that carries both sensor
latitude and longitude.

**Identity.** `source_uid` is the tail number (tag 4), else the platform
designation (tag 10), so each platform is its own track. A set with neither
has no `source_uid`.

**Location.** Sensor latitude and longitude (tags 13, 14) in degrees, and
sensor true altitude (tag 15) in metres.

**Time.** The Precision Time Stamp (microseconds since the Unix epoch), else
receipt time.

| Attribute | Unit | Source |
|---|---|---|
| `heading` | degrees, one decimal, 0 to 360 | tag 5 |
| `pitch` | degrees, one decimal, -20 to 20 | tag 6 |
| `roll` | degrees, one decimal, -50 to 50 | tag 7 |
| `platform_designation` | text | tag 10 |
| `hostility` | MIM `HostilityCodeType` | `default_hostility`, only when configured |

In the vendored ontology, `heading` is declared on `mim:aircraft`, and `pitch`,
`roll` and `platform_designation` are not. Core governs the attributes the
site's ontology declares and keeps the rest as metadata; see
[ATTRIBUTES.md](../ATTRIBUTES.md).

Also sent as attributes:

| Attribute | Content |
|---|---|
| `source_uid` | as above |
| `tail_number` | tag 4 |
| `mission_id` | tag 3 |
| `uas_ls_version` | tag 65 |
| `sensor_hfov_deg`, `sensor_vfov_deg` | tags 16, 17: degrees, two decimals, 0 to 180 |
| `sensor_rel_azimuth_deg`, `sensor_rel_roll_deg` | tags 18, 20: degrees from the platform's axes, three decimals, 0 to 360 |
| `sensor_rel_elevation_deg` | tag 19: degrees from the platform's axes, three decimals, -180 to 180 |
| `slant_range_m` | tag 21: metres from the sensor to the frame centre, one decimal |
| `target_width_m` | tag 22: metres across the frame at its centre, one decimal |
| `frame_center_lat`, `frame_center_lon` | tags 23, 24: degrees, six decimals |
| `frame_center_alt_m` | tag 25: metres, one decimal |

Text tags are trimmed; an empty one is absent.

**Payload.** The whole Local Set, from the Universal Label to the checksum,
verbatim.

## Configuration

Start from [`klv.example.toml`](klv.example.toml). The connector has no
`[options]`. `default_hostility` sets the `hostility` attribute; KLV carries
none of its own, and with it unset none is emitted.

## Behaviour

- Sets are independent; nothing is correlated across frames.
- The ST 0601 error indicators (`i32::MIN` for a latitude, a longitude and
  the sensor relative elevation, `i16::MIN` for pitch and roll) decode as absent. A value of the wrong length
  for its tag is also absent.
- The frame is rejected when the Universal Label is wrong, a BER length is in
  indefinite form or wider than 4 bytes, a length runs past the set, or the
  checksum does not match.

## Limits

- Of the roughly 100 ST 0601 tags, only those above are decoded. Platform
  speeds, the frame corners and target data are payload only.
- The sensor's pointing is relative to the platform. No absolute bearing or
  ground footprint is computed.
- Only the ST 0601 UAS Local Set is accepted. Other MISB local sets, and
  several sets in one frame, are not decoded.

## Run

```sh
cp klv.example.toml klv.toml   # edit source_id, key path and [transport]
ajar-klv ./klv.toml
ajar-klv --profile ./klv.toml  # print the profile the operator registers
```
