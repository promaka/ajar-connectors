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
The first start takes a few minutes. It works when you see
`recording accepted=100 refused=0`. Press Ctrl+C to stop.

## Connect your equipment

Before you start, you need three things:

- **A Linux machine** that can reach both your equipment and Ajar.
- **What your equipment speaks.** Find your equipment in the [list](#connectors).
  Not sure? Look in its manual under "output", "interface" or "protocol", or ask
  whoever supplied it.
- **An invite**, a file such as `radar-1.invite`. [Get one](#get-an-invite) from
  whoever runs Ajar.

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
checks everything, and starts. `generic`, `sapient`, `stanag4676` and the ones that
[send out of Ajar](#connectors) need one more setting: their page gives the exact line.

```sh
sudo ajar-connectors join radar-1.invite
```

**5. Make it restart by itself** after a crash or a restart of the machine: follow
[Keep it running](docs/deploy.md#keep-it-running), once.

To look after it:

```sh
sudo ajar-connectors status             # is it running?
sudo ajar-connectors check radar-1      # what is wrong?
sudo ajar-connectors settings radar-1   # change where the data comes from
sudo ajar-connectors --help             # everything else
```

If you did step 5, [stop the service](docs/deploy.md#keep-it-running) before `settings`.

[Every command](rust/connectors/cli) · [Every way data can arrive](docs/transports.md)

## Get an invite

An invite lets one connector talk to Ajar. It holds the connector's name, its keys
and Ajar's address, so treat it like a password. Each connector needs its own.

**Someone else runs Ajar?** Ask them for one, and tell them:

- a name for the connector, such as `radar-1`
- what your equipment speaks, such as `adsb`

**You run Ajar?** Make it on that machine. It asks what it needs, and writes
`radar-1.invite`:

```sh
ajar invite radar-1
```

Move the file to the connector's machine safely, and delete it once the connector
has joined.

## Connectors

Find your equipment. The name is what you `install`, and its page lists every
setting.

**Into Ajar**

| Your equipment | It speaks | Name | Latest |
|---|---|---|---|
| ADS-B aircraft receiver, such as `dump1090` | ADS-B, SBS-1 format | [`adsb`](rust/connectors/adsb) | [0.8.0](https://github.com/promaka/ajar-connectors/releases/tag/adsb-v0.8.0) |
| AIS receiver or ship's radar | NMEA 0183 | [`ais-nmea`](rust/connectors/ais-nmea) | [0.8.0](https://github.com/promaka/ajar-connectors/releases/tag/ais-nmea-v0.8.0) |
| Air, airport or coastal radar | ASTERIX | [`asterix`](rust/connectors/asterix) | [0.8.0](https://github.com/promaka/ajar-connectors/releases/tag/asterix-v0.8.0) |
| Radar that tracks moving ground vehicles | STANAG 4607 (GMTI) | [`gmti`](rust/connectors/gmti) | [0.8.0](https://github.com/promaka/ajar-connectors/releases/tag/gmti-v0.8.0) |
| Drone or aircraft camera | STANAG 4609, MISB ST 0601 (KLV) | [`klv`](rust/connectors/klv) | [0.9.0](https://github.com/promaka/ajar-connectors/releases/tag/klv-v0.9.0) |
| Small drone, such as PX4 or ArduPilot | MAVLink | [`mavlink`](rust/connectors/mavlink) | [0.8.0](https://github.com/promaka/ajar-connectors/releases/tag/mavlink-v0.8.0) |
| Counter-drone sensor or system | SAPIENT | [`sapient`](rust/connectors/sapient) | [0.8.0](https://github.com/promaka/ajar-connectors/releases/tag/sapient-v0.8.0) |
| Large military drone | STANAG 4586 | [`stanag4586`](rust/connectors/stanag4586) | [0.8.0](https://github.com/promaka/ajar-connectors/releases/tag/stanag4586-v0.8.0) |
| Tracking system | STANAG 4676 | [`stanag4676`](rust/connectors/stanag4676) | [0.8.0](https://github.com/promaka/ajar-connectors/releases/tag/stanag4676-v0.8.0) |
| ATAK, WinTAK or a TAK Server | Cursor on Target | [`tak-cot`](rust/connectors/tak-cot) | [0.8.0](https://github.com/promaka/ajar-connectors/releases/tag/tak-cot-v0.8.0) |
| Anything else that sends simple records | Flat JSON or CSV | [`generic`](rust/connectors/generic) | [0.9.0](https://github.com/promaka/ajar-connectors/releases/tag/generic-v0.9.0) |

**Out of Ajar**

| Name | Sends to | Latest |
|---|---|---|
| [`tak-egress`](rust/connectors/tak-egress) | TAK Server and ATAK | [0.7.0](https://github.com/promaka/ajar-connectors/releases/tag/tak-egress-v0.7.0) |
| [`sapient-egress`](rust/connectors/sapient-egress) | A SAPIENT fusion node | [0.7.0](https://github.com/promaka/ajar-connectors/releases/tag/sapient-egress-v0.7.0) |
| [`generic-egress`](rust/connectors/generic-egress) | Any web service that takes JSON | [0.7.0](https://github.com/promaka/ajar-connectors/releases/tag/generic-egress-v0.7.0) |

**For testing and deployment**

| Name | What it is | Latest |
|---|---|---|
| [`feed-synthetic`](rust/connectors/feed-synthetic) | Made-up data in every format above | [0.7.0](https://github.com/promaka/ajar-connectors/releases/tag/feed-synthetic-v0.7.0) |
| [`synthetic-radar`](rust/examples/synthetic-radar) | Made-up aircraft, already signed | [0.6.7](https://github.com/promaka/ajar-connectors/releases/tag/synthetic-radar-v0.6.7) |
| [Helm chart](deploy/helm/connector) | Runs a connector on Kubernetes | [0.6.6](https://github.com/promaka/ajar-connectors/releases/tag/chart-v0.6.6) |

The connectors that send out need a different invite, and `join` asks where to
deliver. Each one's page gives both commands.

Not on the list? [Write a connector](CONTRIBUTING.md#write-a-connector).

## Your own code

If your own software makes or reads the data, use the library instead of a
connector. [Mapping](docs/mapping-to-mim.md) lists the names and units.

- **Python:** `pip install ajar-connector`, then the [guide](python/README.md)
- **C++:** the [guide](cpp/README.md)
- **Rust:** `cargo add ajar-connector`, then the [template](rust/examples/connector-template)
- **Go:** `go get github.com/promaka/ajar-connectors/go/ajarconnector@latest`, then the [template](go/examples/connector-template)

## Help out

[Contributing](CONTRIBUTING.md) says how to send a change. Report a security
problem [privately](SECURITY.md). Licensed under [Apache-2.0](LICENSE).
