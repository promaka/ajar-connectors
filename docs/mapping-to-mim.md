<!-- SPDX-License-Identifier: Apache-2.0 -->
# Mapping: names and units

Mapping turns your equipment's fields into the names and units Ajar uses. A radar
may report "type 3, 450 knots"; Ajar expects the type `mim:aircraft` and a `speed`
of `231.50` metres a second.

You need this page to send from your own code, set up the `generic` connector, or
write a connector. The other connectors do the mapping for you.

MIM is the NATO-community vocabulary Ajar uses. The exact list of names is
[`vendor/contract/ontology.json`](../vendor/contract/ontology.json). Ask whoever
runs Ajar whether their site uses the same version.

**Nothing warns you about a wrong unit.** Knots sent as `speed` look valid, and
are wrong on the map.

## A complete example

```python
from ajar_connector import EventBuilder, SigningKey, canonical_bytes, seal

ENTITY = {3: "mim:aircraft", 7: "mim:vessel"}
HOSTILITY = {1: "Friend", 2: "Hostile"}


def to_event(track):
    return (
        EventBuilder("acme-1", ENTITY.get(track["type_code"], "mim:object"))
        .new_id()
        .now()
        .location(track["lat"], track["lon"], track["alt_ft"] * 0.3048)  # feet to metres
        .attribute("speed", f"{track['speed_kn'] * 0.514444:.2f}")  # knots to m/s
        .attribute("speed_kn", f"{track['speed_kn']:.1f}")  # the original value
        .attribute("course", f"{track['course_deg']:.1f}")
        .attribute("hostility", HOSTILITY.get(track["iff"], "Unknown"))
        .attribute("source_uid", track["track_id"])
        .payload(track["raw_frame"])
        .build()
    )


track = {
    "type_code": 3, "track_id": "MS-4471", "lat": 25.2707, "lon": 51.5240,
    "alt_ft": 34000, "speed_kn": 450, "course_deg": 271.5, "iff": 1,
    "raw_frame": b"the bytes you received",
}
key = SigningKey.from_seed(open("acme-1.seed", "rb").read())
sealed = seal(canonical_bytes(to_event(track)), key)
```

The other languages have the same calls.

## The rules

1. **Send every field you have as an attribute.** Ajar keeps the ones it knows as
   attributes and moves the rest to the event's metadata, so nothing is refused
   for having an extra field.
2. **Put the original bytes in `payload`.** Nothing is lost, even a field you
   can't map yet.
3. **Convert to the units below, and keep the original** under a name that says
   its unit, such as `speed_kn`.
4. **Put your equipment's own id in `source_uid`.** Never use it as the event id,
   which is new for every event.
5. **Never guess.** If the feed doesn't say it, leave it out.

An event holds at most 64 fields, and 4,096 bytes in one value.

## Which type

| Type | For |
|---|---|
| `mim:aircraft` | Anything that flies, with or without a crew |
| `mim:vessel` | Ships. `mim:surface-vessel` or `mim:subsurface-vessel` when you know which |
| `mim:land-vehicle` | Vehicles on the ground |
| `mim:person`, `mim:unit` | People and military units |
| `mim:facility` | Buildings and sites |
| `mim:sensor` | The sensor itself |
| `mim:object` | You don't know what it is |

These are the common ones; the ontology file has all 22. Aircraft, vessels, land
vehicles and facilities need a location. An unknown type is refused. For a type of
your own, use `x:<your-name>:<type>` and ask for it to be registered.

If the feed says a thing is in the air but not what it is, don't call it an
aircraft. Use `mim:object` and set `environment` to `AIR`.

## Units

| Field | Unit |
|---|---|
| altitude, in `location()` | metres |
| `speed`, `vertical_rate`, `speed_accuracy` | metres a second |
| `heading`, `course`, `angle_accuracy` | degrees |
| `position_accuracy_h_m`, `position_accuracy_v_m` | metres |
| `frequency_hz`, `bandwidth_hz` | hertz |

`heading` is where it points. `course` is where it is going. They differ in wind
or current.

Send an accuracy only when the feed states it in that unit.

## Exact words

Some attributes take only these words, with exactly this spelling and case.

| Attribute | Words |
|---|---|
| `hostility` | `Friend` `AssumedFriend` `Hostile` `AssumedHostile` `Suspect` `Neutral` `AssumedNeutral` `Involved` `AssumedInvolved` `Pending` `Unknown` `Faker` `Joker` |
| `environment`, on `mim:object` only | `AIR` `LAND` `SURFACE` `SUBSURFACE` `SPACE` `UNKNOWN` |
| `alt_id_standard` | `ADEM` `AIS` `ASCA` `ASTERIX` `CoT` `ICAO24` `Link11` `Link16` `Link22` `MAVLink` `MIP2` `MIP31` `MaritimeTrack` `NFFI13` `NVG` `STANAG4676` `UDRA_ID` `UTID` `VMF` |

Any other spelling is treated as an unknown field. For example, if you send
`hostility` as `friendly` instead of `Friend`, the event is accepted but the map
shows the track as unknown, not friendly.

`Faker` and `Joker` are friendly tracks playing the enemy in an exercise.

## Which id

Always send `source_uid`, your equipment's own id for the thing.

If the thing also has an id that other systems use, add two more attributes:
`alt_id` for the id, and `alt_id_standard` for the kind of id. For an aircraft's
address, that is `4CA2D6` and `ICAO24`. Send both or neither.

## Security markings

A marking is not an attribute. A connector takes it from
[its settings](deploy.md#security-markings). In your own code, add policy tags:

| Tag | Means |
|---|---|
| `class:restricted` | The level: `unclassified`, `restricted`, `confidential`, `secret` or `top-secret` |
| `rel:GBR` | Who may see it |
| `policy:NATO` | Whose levels these are |
| `caveat:EXERCISE` | A handling note |

Any other tag is ignored.

[Back to the start](../README.md#find-what-you-need)
