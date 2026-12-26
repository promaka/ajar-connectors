<!-- SPDX-License-Identifier: Apache-2.0 -->
# Ajar for C++

For sending events from your own software, or reading Ajar's events into it. To
connect equipment, use a [ready-made connector](../README.md#connectors) instead.

## 1. Build it

You need CMake, a C++17 compiler and `protoc`: `apt install cmake build-essential
protobuf-compiler libprotobuf-dev`, or `brew install cmake protobuf`.

```bash
curl -LO https://github.com/promaka/ajar-connectors/releases/download/v0.6.6/ajar-connector-cpp-0.6.6.tar.gz
curl -LO https://github.com/promaka/ajar-connectors/releases/download/v0.6.6/ajar-connector-cpp-0.6.6.tar.gz.sha256
sha256sum -c ajar-connector-cpp-0.6.6.tar.gz.sha256

tar xzf ajar-connector-cpp-0.6.6.tar.gz && cd ajar-connector-cpp-0.6.6
cmake -S . -B build -DCMAKE_BUILD_TYPE=Release && cmake --build build -j
./build/conformance          # proves the build makes the bytes Ajar accepts
cmake --install build --prefix /opt/ajar
```

Then in your `CMakeLists.txt`:

```cmake
find_package(ajar_connector REQUIRED)
target_link_libraries(your_service PRIVATE ajar_connector::ajar_connector)
```

The libraries are static, so there is nothing extra to deploy. For a
microcontroller, use [`embedded/`](embedded/): it links no protobuf library and uses no heap.

To try it with no Ajar, run the [template](examples/connector_template.cpp) on one
made-up aircraft. To make it yours, edit the places marked `EDIT`:

```bash
echo "26.4 50.9 11000 0.9" | ./build/connector_template --dry-run
```

## 2. Turn your data into an event

```cpp
#include <ajar/connector.hpp>

ajar::Event event = ajar::EventBuilder("acme-1", "mim:aircraft")
    .new_id()
    .now()
    .location(25.27, 51.52, 10600.0)       // latitude, longitude, metres
    .attribute("speed", "231.50")          // metres a second
    .attribute("source_uid", "4CA2D6")     // your equipment's own id
    .payload(raw_frame)                    // the bytes you received
    .build();
```

Values are text, so format numbers yourself: `std::to_string(231.5)` gives
`231.500000`.

Read [Mapping](../docs/mapping-to-mim.md) before you choose names and units. Then
let the library check your names, offline:

```cpp
for (const auto& fault : ajar::validate(event))
  std::fprintf(stderr, "%s\n", fault.message().c_str());
```

It also names every attribute Ajar doesn't know, such as `source_uid`. That is fine:
Ajar keeps those as metadata, unless the site is in strict mode.

The template does this with `--check`, which exits 1 on a fault, so it can run in
your CI.

## 3. Get registered

Make a signing key. The private half never leaves your machine:

```bash
openssl genpkey -algorithm ed25519 -out connector.key
openssl pkey -in connector.key -outform DER | tail -c 32 > connector.seed
openssl pkey -in connector.key -pubout -outform DER | tail -c 32 | xxd -p -c 64
```

The last line prints the public key. Send it to whoever runs Ajar, with your name
(`source_id`) and the [types](../docs/mapping-to-mim.md#which-type) you will send. They
give you an address and three certificate files. Reading events needs Ajar's
egress key too.

The certificate's key must be PKCS#8 (`BEGIN PRIVATE KEY`). If it says
`BEGIN EC PRIVATE KEY`, convert it:

```bash
openssl pkcs8 -topk8 -nocrypt -in client-sec1.key -out client.key
```

## 4. Send

The library signs. Publishing uses your own NATS client:

```cpp
std::array<std::uint8_t, 32> seed{};     // the 32 bytes of connector.seed
std::ifstream file("connector.seed", std::ios::binary);
if (!file.read(reinterpret_cast<char*>(seed.data()), seed.size()))
  throw std::runtime_error("cannot read connector.seed");
auto key = ajar::SigningKey::from_seed(seed);

auto sealed = ajar::seal(ajar::canonical_bytes(event), key);
publish("ajar.ingest.acme-1", sealed);   // ajar.ingest.<source_id>
```

The template shows the whole path with the `cnats` client and certificates.

## Read Ajar's events

Subscribe to `ajar.egress.signed.>` with your NATS client, and give each message to
the library:

```cpp
ajar::ConsumerGuards guards;
guards.skip_source_ids = {"acme-1"};     // skip your own events

ajar::ConsumerStats stats;               // accepted, rejected, skipped
const auto on_message = ajar::verifying_handler(
    kEgressKey, guards, &stats, [](ajar::Delivery d) { handle(d.event); });

// In your subscription loop, with a std::vector<std::uint8_t> and a std::string:
on_message(msg_bytes, msg_subject);
```

`handle` only sees events whose signature is good. The same event can arrive
twice, so skip an `event.id()` you have already seen. Never subscribe to
`ajar.cue.>`: it is a separate channel for controlling effectors.

## Change the library

```bash
cmake -S . -B build && cmake --build build -j && ctest --test-dir build
```

[Back to the start](../README.md#find-what-you-need)
