# Kafka ingest demo (KRaft — no ZooKeeper)

**Author:** Roberto de Souza ([rabbittrix@hotmail.com](mailto:rabbittrix@hotmail.com))

This example shows how JZero is meant to consume Kafka **without a JVM in the hot path**: a fixed 20-byte record layout, scoring logic you can **AOT-compile today**, and a Rust host that already speaks modern Kafka (transactions, `read_committed`).

## What is surprising here?

| Expectation | What this demo does |
|-------------|---------------------|
| “Kafka needs ZooKeeper” | **KRaft only** — `apache/kafka:3.8.1` combined broker + controller |
| “Consumers read JSON” | **Binary fixed layout** (5× little-endian `i32`) — no parse tree, no `String` |
| “Poison messages appear” | Producer **aborts a transaction mid-batch**; `read_committed` consumers never see the aborted half |
| “Fraud rules live in Spring” | Rules live in `java/IngestHotPath.java` → **`jzero-aot compile`** native golden test |
| “Rust rewrites the business logic” | Host links **`IngestScoring_runGolden` / `_action`** via `host/build.rs`; `ingest-demo match` runs the AOT golden. Consume uses the same math in Rust until Win64 multi-arg JZero calls from the host are hardened. |

## Layout (zero-copy target)

```text
 offset | field
--------+-------------
 0..3   | magic 0x4A5A3031  ("JZ01")
 4..7   | accountId
 8..11  | amountCents
 12..15 | flags
 16..19 | version (=1)
```

Phase 1b represents the payload as `int[]` with five elements; Phase 2+ will map Kafka bytes → `@ZeroCopy` view without copying.

## Quick start (Docker)

Requires [Docker Desktop](https://www.docker.com/products/docker-desktop/) (Windows/macOS/Linux).

```powershell
cd examples\kafka-consumer
.\scripts\demo.ps1
```

Or step by step:

```powershell
docker compose up -d kafka
docker compose --profile demo build ingest-demo

# Native golden path (JZero compiler, from repo root)
cargo run -p jzero-aot-cli --release -- compile examples/kafka-consumer/java/IngestHotPath.java -o ingest-hotpath
.\ingest-hotpath.exe   # expect: IngestHotPath native golden ok

# Broker pipeline (inside compose network)
docker compose --profile demo run --rm ingest-demo --bootstrap kafka:9092 wait
docker compose --profile demo run --rm ingest-demo --bootstrap kafka:9092 match
docker compose --profile demo run --rm ingest-demo --bootstrap kafka:9092 init-topic
docker compose --profile demo run --rm ingest-demo --bootstrap kafka:9092 produce --count 60
docker compose --profile demo run --rm ingest-demo --bootstrap kafka:9092 consume --max-messages 15
```

## Commands (`ingest-demo`)

| Subcommand | Purpose |
|------------|---------|
| `wait` | Block until brokers respond |
| `init-topic` | Create `jzero.ingest.v1` (3 partitions) |
| `produce` | Transactional burst; **aborts** halfway then commits the rest |
| `consume` | `isolation.level=read_committed`, scores on stack buffer |
| `match` | Offline check Rust == Java golden vector |

Build the host locally (needs CMake + LLVM for `rdkafka`):

```bash
cd examples/kafka-consumer/host
cargo run --release -- --bootstrap localhost:9092 match
```

## Roadmap tie-in

| Phase | This folder |
|-------|-------------|
| **1b** | `IngestHotPath.java` compiles with `jzero-aot` today |
| **2** | Real `@ZeroCopy` view over record bytes |
| **5** | Done — `IngestScoring.java` + `--library --object`; host links symbols in the consume loop |

## Files

| Path | Role |
|------|------|
| [`docker-compose.yml`](docker-compose.yml) | KRaft Kafka + optional `ingest-demo` image |
| [`java/IngestHotPath.java`](java/IngestHotPath.java) | Golden executable demo (`main` + score) |
| [`java/IngestScoring.java`](java/IngestScoring.java) | Library scoring for Rust host link |
| [`host/`](host/) | Rust `rdkafka` producer/consumer |
| [`scripts/demo.ps1`](scripts/demo.ps1) | One-shot Windows demo |

Modern Kafka references: [KRaft overview](https://kafka.apache.org/documentation/#kraft), [transactions](https://kafka.apache.org/documentation/#semantics).
