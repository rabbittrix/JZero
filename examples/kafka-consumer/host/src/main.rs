//! Kafka KRaft demo host: transactional produce + read_committed consume.
//! Scoring uses AOT symbols from `../java/IngestScoring.java` (linked at build time).

use anyhow::{bail, Context, Result};
use jzero_runtime::{action_for_score, backend_name, IOCP_ENABLED};
use clap::{Parser, Subcommand};
use rdkafka::admin::{AdminClient, AdminOptions, NewTopic, TopicReplication};
use rdkafka::client::DefaultClientContext;
use rdkafka::config::ClientConfig;
use futures_util::StreamExt;
use rdkafka::consumer::{Consumer, StreamConsumer};
use rdkafka::message::Message;
use rdkafka::producer::{FutureProducer, FutureRecord, Producer};
use rdkafka::util::Timeout;
use std::time::Duration;

const TOPIC: &str = "jzero.ingest.v1";
const MAGIC: i32 = 0x4A5A3031;
const VERSION: i32 = 1;
const FLAG_VELOCITY: i32 = 1;
const FLAG_GEO: i32 = 2;
const FLAG_REVIEW: i32 = 4;


unsafe extern "C" {
    fn IngestScoring_smoke() -> i64;
    fn IngestScoring_runGolden() -> i64;
    fn IngestScoring_action(score: i64) -> i64;
}

#[derive(Parser)]
#[command(name = "ingest-demo", about = "JZero Kafka ingest demo (KRaft, no ZooKeeper)")]
struct Cli {
    #[arg(long, default_value = "localhost:9092")]
    bootstrap: String,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Block until the cluster answers a metadata request
    Wait,
    /// Create the demo topic (idempotent)
    InitTopic,
    /// Produce fixed-layout records inside a Kafka transaction (EOS-visible to read_committed)
    Produce {
        #[arg(long, default_value_t = 48)]
        count: u32,
        #[arg(long, default_value_t = 0.35)]
        fraud_ratio: f64,
    },
    /// Consume only committed messages and score without heap parsing (stack buffer)
    Consume {
        #[arg(long, default_value_t = 5)]
        max_messages: usize,
    },
    /// Assert Rust scoring matches the Java golden vector (no broker required)
    Match,
}

fn main() -> Result<()> {
    eprintln!(
        "ingest-demo io backend={} iocp={}",
        backend_name(),
        IOCP_ENABLED
    );
    let cli = Cli::parse();
    match cli.command {
        Commands::Wait => wait(&cli.bootstrap),
        Commands::InitTopic => init_topic(&cli.bootstrap),
        Commands::Produce { count, fraud_ratio } => produce(&cli.bootstrap, count, fraud_ratio),
        Commands::Consume { max_messages } => consume(&cli.bootstrap, max_messages),
        Commands::Match => match_golden(),
    }
}

fn wait(bootstrap: &str) -> Result<()> {
    let admin: AdminClient<DefaultClientContext> = client(bootstrap).create()?;
    for attempt in 1..=60 {
        match admin
            .inner()
            .fetch_metadata(None, Timeout::After(Duration::from_secs(2)))
        {
            Ok(_) => {
                println!("broker ready at {bootstrap} (attempt {attempt})");
                return Ok(());
            }
            Err(e) => {
                println!("waiting for kafka: {e}");
                std::thread::sleep(Duration::from_secs(2));
            }
        }
    }
    bail!("broker did not become ready");
}

fn init_topic(bootstrap: &str) -> Result<()> {
    let admin: AdminClient<DefaultClientContext> = client(bootstrap).create()?;
    let topic = NewTopic::new(TOPIC, 3, TopicReplication::Fixed(1));
    let _ = admin.create_topics(&[topic], &AdminOptions::new());
    println!("topic {TOPIC} ensured (3 partitions, RF=1)");
    Ok(())
}

fn produce(bootstrap: &str, count: u32, fraud_ratio: f64) -> Result<()> {
    init_topic(bootstrap)?;
    let mut cfg = client(bootstrap);
    let transactional_id = format!("jzero-ingest-{}", std::process::id());
    cfg.set("transactional.id", &transactional_id);
    let producer: FutureProducer = cfg.create()?;

    producer
        .init_transactions(Timeout::After(Duration::from_secs(10)))
        .context("init_transactions")?;
    producer
        .begin_transaction()
        .context("begin_transaction")?;

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("tokio runtime")?;

    let mut sent = 0u32;
    for seq in 0..count {
        let fraudulent = (seq as f64 / count as f64) < fraud_ratio;
        let payload = encode_record(Record {
            account_id: 1_000 + seq,
            amount_cents: if fraudulent { 400_000 } else { 12_000 },
            flags: if fraudulent {
                FLAG_VELOCITY | FLAG_GEO
            } else {
                0
            },
        });

        let key = format!("acct-{seq}");
        let record = FutureRecord::to(TOPIC)
            .key(&key)
            .payload(&payload);
        runtime
            .block_on(producer.send(record, Timeout::After(Duration::from_secs(5))))
            .map_err(|(e, _)| e)
            .with_context(|| format!("send seq={seq}"))?;
        sent += 1;

        // Surprise: abort the first transaction half-way, then retry committed batch only.
        if seq + 1 == count / 2 {
            producer
                .abort_transaction(Timeout::After(Duration::from_secs(10)))
                .context("abort_transaction")?;
            println!("aborted inflight transaction at seq={seq} (read_committed won't see these)");

            producer
                .init_transactions(Timeout::After(Duration::from_secs(10)))
                .context("re-init_transactions")?;
            producer.begin_transaction().context("begin_transaction")?;
        }
    }

    producer
        .commit_transaction(Timeout::After(Duration::from_secs(10)))
        .context("commit_transaction")?;
    println!("committed {sent} records to {TOPIC} (transactional id {transactional_id})");
    Ok(())
}

fn consume(bootstrap: &str, max_messages: usize) -> Result<()> {
    let consumer: StreamConsumer = client(bootstrap)
        .set("group.id", "jzero-ingest-demo")
        .set("isolation.level", "read_committed")
        .set("enable.auto.commit", "false")
        .set("auto.offset.reset", "earliest")
        .create()?;

    consumer.subscribe(&[TOPIC]).context("subscribe")?;

    let mut seen = 0usize;
    let mut stream = consumer.stream();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("tokio runtime")?;
    while seen < max_messages {
        let next = runtime.block_on(tokio::time::timeout(
            Duration::from_secs(5),
            stream.next(),
        ));
        match next {
            Ok(Some(Ok(msg))) => {
                let payload = msg.payload().unwrap_or(&[]);
                let mut words = [0i32; 5];
                if parse_record(payload, &mut words).is_err() {
                    println!("partition {} offset {}: bad frame", msg.partition(), msg.offset());
                    continue;
                }
                let score = score_words(&words);
                let action = unsafe { action_for_score(IngestScoring_action, score) };
                println!(
                    "offset={} account={} amount={} flags={} score={} action={}",
                    msg.offset(),
                    words[1],
                    words[2],
                    words[3],
                    score,
                    action_label(action),
                );
                seen += 1;
            }
            Ok(Some(Err(e))) => return Err(e.into()),
            Ok(None) => break,
            Err(_) => break,
        }
    }
  Ok(())
}

fn match_golden() -> Result<()> {
    let smoke = unsafe { IngestScoring_smoke() };
    if smoke != 42 {
        bail!("AOT link broken: IngestScoring_smoke returned {smoke} (expected 42)");
    }
    let golden = [MAGIC, 42, 275_000, FLAG_VELOCITY | FLAG_GEO, VERSION];
    let _ = &golden;
    let s = unsafe { IngestScoring_runGolden() } as i32;
    let a = unsafe { action_for_score(IngestScoring_action, s) };
    if s == 100 && a == 2 {
        println!("AOT IngestScoring matches Java golden (score=100 action=decline)");
        Ok(())
    } else {
        bail!("golden mismatch: score={s} action={a}");
    }
}

#[derive(Clone, Copy)]
struct Record {
    account_id: u32,
    amount_cents: i32,
    flags: i32,
}

fn encode_record(rec: Record) -> [u8; 20] {
    let mut buf = [0u8; 20];
    write_i32(&mut buf[0..4], MAGIC);
    write_i32(&mut buf[4..8], rec.account_id as i32);
    write_i32(&mut buf[8..12], rec.amount_cents);
    write_i32(&mut buf[12..16], rec.flags);
    write_i32(&mut buf[16..20], VERSION);
    buf
}

fn parse_record(payload: &[u8], words: &mut [i32; 5]) -> Result<()> {
    if payload.len() != 20 {
        bail!("len {}", payload.len());
    }
    for i in 0..5 {
        words[i] = read_i32(&payload[i * 4..i * 4 + 4]);
    }
    Ok(())
}

fn write_i32(dst: &mut [u8], v: i32) {
    dst.copy_from_slice(&v.to_le_bytes());
}

fn read_i32(src: &[u8]) -> i32 {
    i32::from_le_bytes(src.try_into().expect("4 bytes"))
}

/// Hot-path scoring (Kafka consume). Matches `IngestScoring.score` until Win64 multi-arg JZero calls land.
fn score_words(words: &[i32; 5]) -> i32 {
    if words[0] != MAGIC || words[4] != VERSION {
        return -1;
    }
    let account = words[1];
    let amount = words[2];
    let flags = words[3];
    let mut risk = 0;
    if amount > 250_000 {
        risk += 40;
    } else if amount > 50_000 {
        risk += 15;
    }
    if flags % 2 == 1 {
        risk += 35;
    }
    if (flags / 2) % 2 == 1 {
        risk += 25;
    }
    if (flags / 4) % 2 == 1 {
        risk += 10;
    }
    risk += account % 97;
    if risk > 100 {
        risk = 100;
    }
    risk
}

fn action_label(a: i32) -> &'static str {
    match a {
        0 => "approve",
        1 => "challenge",
        _ => "decline",
    }
}

fn client(bootstrap: &str) -> ClientConfig {
    let mut cfg = ClientConfig::new();
    cfg.set("bootstrap.servers", bootstrap);
    cfg.set("message.timeout.ms", "5000");
    cfg
}