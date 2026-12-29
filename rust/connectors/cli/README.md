<!-- SPDX-License-Identifier: Apache-2.0 -->
# ajar-connectors

Installs, enrols and runs Ajar connectors on one machine. The operator sends an
invite from Core; this command turns it into a running connector.

## Setup

Unpack the release tarball (or a package tar from the operator) and run its
binary once:

```sh
sudo ./ajar-connectors setup          # /opt/ajar-connectors, for every user
./ajar-connectors setup               # ~/.ajar-connectors, for you only
./ajar-connectors setup --dir <dir>   # another folder
```

For every user, `setup` links `/usr/local/bin/ajar-connectors`, and every
command then runs with `sudo`, since the folder belongs to root. For one user it
prints the line that puts the command on your PATH. A package tar's `packages/`
folder is copied in, so its connectors install without a network.

## A connector from an invite

```sh
sudo ajar-connectors install adsb          # from packages/, a binary file, or GitHub
sudo ajar-connectors join radar-1.invite   # check, preflight, create and start
sudo ajar-connectors status
```

Without `sudo` for a setup in your own folder.

`install adsb --file <binary>` installs a binary from this machine, such as one
you built, as version `local`.

`join` refuses an invite for a connector type that is not installed, and names
the `install` command. When the invite holds no transport, `join` asks how the
connector gets its feed, or takes it from `--transport`:

```sh
ajar-connectors join radar-1.invite --transport tcp-client:10.0.0.6:30003
ajar-connectors join radar-1.invite --transport kind=tcp-server,bind=0.0.0.0:10110,framing=line
```

For MQTT, `join` also asks for the topic, TLS and the broker login:

```sh
ajar-connectors join radar-1.invite \
  --transport kind=mqtt,host=broker:8883,topic=tracks/#,tls=true,username=radar-1,password_file=/etc/ajar/mqtt.password
```

The menu offers the common kinds; the others, and settings beyond an address,
go in `--transport` as `kind=<kind>,<key>=<value>,...`. A transport in the
invite can't be changed at join. An egress connector also needs a target,
asked for or given with `--target`.

`settings` shows what a connector is set to, and changes its transport, or the
target of an egress connector:

```sh
ajar-connectors settings radar-1      # shows, then asks, offering the current values
ajar-connectors settings radar-1 --transport tcp-client:10.0.0.6:30003
ajar-connectors settings tak-1 --target tls://takserver:8089
```

It checks the new value first. A running connector is restarted; if it does not
start, it goes back to the old value. `--transport` replaces every setting of the
transport, so give them all. A transport the invite sets can't be changed here
either. The connector's own options are in the `settings.toml` it names.

When the connector's keys must never leave this machine, ask for an invite
instead:

```sh
ajar-connectors request adsb radar-1  # writes radar-1.request for the operator
ajar-connectors join radar-1.invite   # the invite that answers it
```

## Commands

| Command | Does |
|---|---|
| `setup` | creates the root folder and puts the command on the PATH |
| `install <type>[@version]` | installs from `packages/`, a binary file `./ajar-<type>` or `--file <binary>`, or an online release |
| `update [<type>]` | installs newer versions and asks per instance whether to move it |
| `list [--available]` | what is installed, in `packages/` and in the current folder; online with `--available` |
| `uninstall <type>@<version>` | removes a version no instance uses |
| `join <file>.invite` | enrols and starts a connector; `--transport` sets its feed, `--check` changes nothing |
| `request <type> <id>` | makes the keys here and the request file for the operator |
| `run <type>[@version] <config>` | runs a connector in the foreground with a config file |
| `start`, `stop`, `logs`, `remove` `<id>` | one instance |
| `settings <id>` | shows what an instance is set to; changes its transport or target, and restarts it if it runs |
| `status` | every instance and whether it runs |
| `check <id>`, `check --config <file> [--consumer <id>]` | the preflight `join` runs |

Every question has a flag, so scripts can pass flags instead. `setup`,
`install`, `update`, `uninstall`, `join`, `request`, `settings` and `remove` show a plan
first and ask to continue; `--yes` skips that.

## Folders

```
<root>/
  ajar-connectors.toml
  bin/ajar-connectors
  connectors/<type>/<version>/    installed connector types
  packages/                       release tarballs with their .sha256
  instances/<connector-id>/       one per enrolled connector
```

An instance folder holds the invite's certificates and keys, `instance.toml`,
`settings.toml`, the `config.toml` written at every start, the log and the pid.
Local settings such as `marking`, `spool` or a consumer's `[tak]` table go in
the instance's `settings.toml`; a setting the invite decides is refused there.

## Limits

- Connectors run as background processes with a pid file. Restarting one after a
  crash or a reboot takes [a systemd service](../../../docs/deploy.md#keep-it-running).
- `start` runs on Linux only. On other systems use `run`.
- Connectors are released for x86_64 and aarch64 Linux with glibc.
