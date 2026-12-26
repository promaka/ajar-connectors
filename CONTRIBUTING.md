<!-- SPDX-License-Identifier: Apache-2.0 -->
# Contributing

Thanks for helping. Found a bug, or want something? [Open an issue](https://github.com/promaka/ajar-connectors/issues/new/choose).
Report a security problem [privately](SECURITY.md), never in a public issue.

## Write a connector

First check that the [`generic` connector](rust/connectors/generic) can't read the
feed: it handles JSON and CSV with settings alone.

1. Make the skeleton. It builds and passes its tests from the start:

   ```bash
   scripts/new-connector.sh my-radar
   ```

2. Edit one file, `rust/connectors/my-radar/src/my_radar.rs`. It turns the bytes
   of one message into events. Connecting, signing and sending are done for you.
3. Follow [AGENTS.md](AGENTS.md), the full specification, for a person or a coding
   agent. [Mapping](docs/mapping-to-mim.md) lists the names and units.
4. Run the checks:

   ```bash
   cd rust/connectors
   cargo test -p ajar-my-radar
   cargo clippy -p ajar-my-radar --all-targets -- -D warnings
   cargo fmt -p ajar-my-radar --check
   ```

We accept a connector for a format when it:

- keeps every message whole, in the event's payload;
- is checked against something independent, such as an open decoder or published
  samples, and not only against our own reading of the document;
- can be published legally. No classified, export-controlled or restricted
  specifications, and no real operational recordings.

Ask in an issue first if you are not sure about the last two. You can also keep a
connector private: nothing here needs you to publish it.

## Send a change

1. Fork the repository and make a branch from `main`.
2. Make the change. Code follows [STYLE.md](STYLE.md), and every source file
   starts with `SPDX-License-Identifier: Apache-2.0`.
3. Run the [checks](#checks) for what you changed.
4. Sign off each commit with `git commit -s`. This certifies, under the
   [Developer Certificate of Origin](https://developercertificate.org/), that you
   have the right to submit the work under Apache-2.0.
5. Open a pull request against `main`. It needs green CI and an approving review
   from a [maintainer](.github/CODEOWNERS), and is squash-merged.

Never commit a key or a certificate. Never change what `vendor/contract/` holds to
make a test pass: every library must reproduce those bytes exactly.

## Checks

| Changed | Run |
|---|---|
| A connector | `cd rust/connectors && cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` |
| The Rust library | the same in `rust`, then in `rust/examples` |
| Go | `cd go && gofmt -l . && go vet ./... && go test ./...`, then the same in `go/examples` |
| Python | `cd python && python -m pytest -q && PYTHONPATH=. python conformance/golden_vectors.py` |
| C++ | `cmake -S cpp -B cpp/build && cmake --build cpp/build -j && ctest --test-dir cpp/build` |
| Anything | `./scripts/check-license-headers.sh && ./scripts/check-contract.sh` |

## Releases

Every connector has its own version. **Merging a new version to `main` releases it.**

To release a connector, in one pull request:

1. Raise `version` in its `Cargo.toml`. A fix is a patch, a new field or option a
   minor, and renaming or removing anything it emits or reads a major.
2. Add a `## [X.Y.Z] - <date>` entry to its `CHANGELOG.md`.
3. Update its row in the README's [connector table](README.md#connectors).

A new connector has `release = false` in its `Cargo.toml`. Set it to `true` for the
first release. The Helm chart works the same way, with its version in `Chart.yaml`.
If a release fails, re-run `tag-releases`, or `release-connector` once the tag
exists, from the Actions tab.

The libraries share one version and are released by pushing a `vX.Y.Z` tag on
`main`. `scripts/check-versions.sh` and `scripts/check-doc-pins.sh` must pass first,
and the root `CHANGELOG.md` needs an entry.

[Back to the start](README.md#find-what-you-need)
