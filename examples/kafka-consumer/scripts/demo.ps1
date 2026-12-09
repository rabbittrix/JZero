# End-to-end JZero Kafka ingest demo (KRaft). Requires Docker Desktop.
$ErrorActionPreference = "Stop"
$KafkaDir = Split-Path -Parent $PSScriptRoot
$Repo = Split-Path -Parent $KafkaDir

Push-Location $KafkaDir
try {
    Write-Host "==> Starting Kafka (KRaft, no ZooKeeper)..."
    docker compose up -d kafka
    docker compose --profile demo build ingest-demo | Write-Host

    Write-Host "==> Waiting for broker..."
    docker compose --profile demo run --rm ingest-demo --bootstrap kafka:9092 wait

    Write-Host "==> Native golden path (JZero-compilable Java)..."
    Push-Location $Repo
    cargo run -p jzero-aot-cli --release -- compile `
        examples/kafka-consumer/java/IngestHotPath.java -o ingest-hotpath 2>&1 | Write-Host
    if (Test-Path ".\ingest-hotpath.exe") { & ".\ingest-hotpath.exe" } else { & ".\ingest-hotpath" }
    Pop-Location

    Write-Host "==> Rust/Java scoring contract (offline)..."
    docker compose --profile demo run --rm ingest-demo --bootstrap kafka:9092 match

    Write-Host "==> Transactional produce (with mid-flight abort surprise)..."
    docker compose --profile demo run --rm ingest-demo --bootstrap kafka:9092 `
        init-topic
    docker compose --profile demo run --rm ingest-demo --bootstrap kafka:9092 `
        produce --count 60 --fraud-ratio 0.4

    Write-Host "==> Consume read_committed only..."
    docker compose --profile demo run --rm -e RUST_LOG=warn ingest-demo --bootstrap kafka:9092 `
        consume --max-messages 12

    Write-Host "Done. Aborted half-batch records are invisible to read_committed."
}
finally {
    Pop-Location
}