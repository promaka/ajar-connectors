<!-- SPDX-License-Identifier: Apache-2.0 -->
# Ajar connectors

[![ci](https://github.com/promaka/ajar-connectors/actions/workflows/ci.yml/badge.svg)](https://github.com/promaka/ajar-connectors/actions/workflows/ci.yml)

A connector is a small program that sits next to your equipment. It reads what
the equipment sends, signs it, and passes it to Ajar.

```mermaid
flowchart LR
    A[Your equipment] --> B[Connector<br/>reads and signs] --> C[Ajar<br/>checks and stores] --> D[Connector<br/>sends out] --> E[Your map or app]
```

## Find what you need

| I want to... | Go to |
|---|---|
| See it work, with no equipment | [Try it](#try-it) |
| Connect my equipment | [Connect your equipment](#connect-your-equipment) |
| Run it for real, or fix it | [Deploy](docs/deploy.md) |
| Send or read data from my own code | [Your own code](#your-own-code) |
| Add a format that is not listed | [Contributing](CONTRIBUTING.md#write-a-connector) |
| Know how it works, and why to trust it | [How it works](docs/how-it-works.md) |

```mermaid
flowchart LR
    README([README<br/>start here])
    README --> ONE[Each connector's page<br/>every setting]
    README --> DEPLOY[Deploy<br/>run it for real]
    README --> CODE[Language guides<br/>your own code]
    README --> CONTRIB[Contributing<br/>write a connector]
    README --> HOW[How it works<br/>signing and trust]
    ONE --> TRANSPORTS[Transports<br/>how data arrives]
    CODE --> MAPPING[Mapping<br/>names and units]
    CONTRIB --> MAPPING
    HOW --> WIRE[Wire contract<br/>the exact format]
```

## Try it

You need [Docker](https://docs.docker.com/get-docker/), and nothing else.

```sh
git clone https://github.com/promaka/ajar-connectors
cd ajar-connectors
docker compose -f deploy/dev/compose.yml up --build
```

This sends made-up aircraft through a real signed connection and stores them.
The first start takes a few minutes. Press Ctrl+C to stop.

## Connect your equipment

You need a Linux machine and an [invite](#get-an-invite): one file, such as
`radar-1.invite`.

**1. Download** `ajar-connectors` [0.8.0](https://github.com/promaka/ajar-connectors/releases/tag/connectors-v0.8.0).
Pick the `x86_64` file for most computers, or `aarch64` for ARM ones such as a
Raspberry Pi.

**2. Set it up**, once:

```sh
tar xzf ajar-connectors-*.tar.gz
sudo ./ajar-connectors-*/ajar-connectors setup
```

**3. Install** the connector for your equipment, from the [list below](#connectors):

```sh
sudo ajar-connectors install adsb
```

**4. Join** with your invite. It asks where your equipment's data comes from,
checks everything, and starts:

```sh
sudo ajar-connectors join radar-1.invite
```

To look after it:

```sh
sudo ajar-connectors status             # is it running?
sudo ajar-connectors check radar-1      # what is wrong?
sudo ajar-connectors settings radar-1   # change where the data comes from
sudo ajar-connectors --help             # everything else
```

[Every command](rust/connectors/cli) · [Every way data can arrive](docs/transports.md)

## Get an invite

An invite holds the connector's name, its keys and Ajar's address. Treat it like
a password. Ask whoever runs Ajar for one, and tell them a name, such as
`radar-1`, and what your equipment speaks. If you run Ajar yourself, make it there:

```sh
ajar invite radar-1 --connector adsb --entities mim:
```

## Connectors

Find what your equipment speaks. The name is what you `install`, and its page
lists every setting.

**Into Ajar**

| Name | Reads | Latest |
|---|---|---|
| [`adsb`](rust/connectors/adsb) | Aircraft: ADS-B | [0.8.0](https://github.com/promaka/ajar-connectors/releases/tag/adsb-v0.8.0) |
| [`ais-nmea`](rust/connectors/ais-nmea) | Ships: AIS and radar over NMEA 0183 | [0.8.0](https://github.com/promaka/ajar-connectors/releases/tag/ais-nmea-v0.8.0) |
| [`asterix`](rust/connectors/asterix) | Radar: ASTERIX | [0.8.0](https://github.com/promaka/ajar-connectors/releases/tag/asterix-v0.8.0) |
| [`gmti`](rust/connectors/gmti) | Moving ground targets: STANAG 4607 | [0.8.0](https://github.com/promaka/ajar-connectors/releases/tag/gmti-v0.8.0) |
| [`klv`](rust/connectors/klv) | Drone video data: STANAG 4609, MISB ST 0601 | [0.9.0](https://github.com/promaka/ajar-connectors/releases/tag/klv-v0.9.0) |
| [`mavlink`](rust/connectors/mavlink) | Drones: MAVLink | [0.8.0](https://github.com/promaka/ajar-connectors/releases/tag/mavlink-v0.8.0) |
| [`sapient`](rust/connectors/sapient) | Counter-drone sensors: SAPIENT | [0.8.0](https://github.com/promaka/ajar-connectors/releases/tag/sapient-v0.8.0) |
| [`stanag4586`](rust/connectors/stanag4586) | Military drones: STANAG 4586 | [0.8.0](https://github.com/promaka/ajar-connectors/releases/tag/stanag4586-v0.8.0) |
| [`stanag4676`](rust/connectors/stanag4676) | Tracks: STANAG 4676 | [0.8.0](https://github.com/promaka/ajar-connectors/releases/tag/stanag4676-v0.8.0) |
| [`tak-cot`](rust/connectors/tak-cot) | TAK: Cursor on Target | [0.8.0](https://github.com/promaka/ajar-connectors/releases/tag/tak-cot-v0.8.0) |
| [`generic`](rust/connectors/generic) | Any flat JSON or CSV | [0.9.0](https://github.com/promaka/ajar-connectors/releases/tag/generic-v0.9.0) |

**Out of Ajar**

| Name | Sends to | Latest |
|---|---|---|
| [`tak-egress`](rust/connectors/tak-egress) | TAK Server and ATAK | [0.6.7](https://github.com/promaka/ajar-connectors/releases/tag/tak-egress-v0.6.7) |
| [`sapient-egress`](rust/connectors/sapient-egress) | A SAPIENT fusion node | [0.6.7](https://github.com/promaka/ajar-connectors/releases/tag/sapient-egress-v0.6.7) |
| [`generic-egress`](rust/connectors/generic-egress) | Any web service that takes JSON | [0.7.0](https://github.com/promaka/ajar-connectors/releases/tag/generic-egress-v0.7.0) |

**For testing and deployment**

| Name | What it is | Latest |
|---|---|---|
| [`feed-synthetic`](rust/connectors/feed-synthetic) | Made-up data in every format above | [0.7.0](https://github.com/promaka/ajar-connectors/releases/tag/feed-synthetic-v0.7.0) |
| [`synthetic-radar`](rust/examples/synthetic-radar) | Made-up aircraft, already signed | [0.6.7](https://github.com/promaka/ajar-connectors/releases/tag/synthetic-radar-v0.6.7) |
| [Helm chart](deploy/helm/connector) | Runs a connector on Kubernetes | [0.6.6](https://github.com/promaka/ajar-connectors/releases/tag/chart-v0.6.6) |

The connectors that send out need an invite made with `--consumer`, and `join`
asks where to deliver.

Not on the list? [Write a connector](CONTRIBUTING.md#write-a-connector).

## Your own code

If your own software makes or reads the data, use the library instead of a
connector. [Mapping](docs/mapping-to-mim.md) lists the names and units.

- **Python:** `pip install ajar-connector==0.6.6`, then the [guide](docs/embedding-python.md)
- **C++:** the [guide](docs/embedding-cpp.md)
- **Rust:** `cargo add ajar-connector@0.6.6`, then the [template](rust/examples/connector-template)
- **Go:** `go get github.com/promaka/ajar-connectors/go/ajarconnector@v0.6.6`, then the [template](go/examples/connector-template)

## Help out

[Contributing](CONTRIBUTING.md) says how to send a change. Report a security
problem [privately](SECURITY.md). Licensed under [Apache-2.0](LICENSE).
