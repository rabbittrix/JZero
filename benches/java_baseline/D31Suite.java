import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.HashMap;
import java.util.Random;
import java.util.zip.CRC32;

/** Phase D.3.1 Java (HotSpot) baselines — seed 0x4A5A3031. */
public class D31Suite {
    static final long SEED = 0x4A5A3031L;
    static final int WARMUP = 3;
    static final int SAMPLES = 20;

    static byte[] payload1m(byte[] out) {
        Random r = new Random(SEED);
        r.nextBytes(out);
        return out;
    }

    static long crc32Checked(byte[] data) {
        CRC32 c = new CRC32();
        for (int i = 0; i < data.length; i++) {
            c.update(data[i]);
        }
        return c.getValue();
    }

    static long crc32Bulk(byte[] data) {
        CRC32 c = new CRC32();
        c.update(data, 0, data.length);
        return c.getValue();
    }

    static long parseOrderChecked(byte[] bytes) {
        long acc = 0;
        for (int i = 0; i < 50; i++) {
            int off = i * 4;
            int v = (bytes[off] & 0xFF)
                    | ((bytes[off + 1] & 0xFF) << 8)
                    | ((bytes[off + 2] & 0xFF) << 16)
                    | ((bytes[off + 3] & 0xFF) << 24);
            acc ^= v;
        }
        return acc;
    }

    static long parseOrderBuffer(byte[] bytes) {
        ByteBuffer buf = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN);
        long acc = 0;
        for (int i = 0; i < 50; i++) {
            acc ^= buf.getInt();
        }
        return acc;
    }

    static int classify(byte b) {
        if (b < 64) return 1;
        if (b < 128) return 2;
        if (b < 192) return 3;
        return 4;
    }

    static long branchChecked(byte[] data) {
        long acc = 0;
        for (int i = 0; i < data.length; i++) {
            acc += classify(data[i]);
        }
        return acc;
    }

    static HashMap<Integer, Integer> buildMap() {
        Random r = new Random(SEED ^ 0x1A4EA00L);
        HashMap<Integer, Integer> m = new HashMap<>(10_000);
        for (int i = 0; i < 10_000; i++) {
            m.put(r.nextInt(), r.nextInt());
        }
        return m;
    }

    static int[] lookupKeys() {
        Random r = new Random(SEED ^ 100);
        int[] keys = new int[100_000];
        for (int i = 0; i < keys.length; i++) {
            keys[i] = r.nextInt();
        }
        return keys;
    }

    static long lookup(HashMap<Integer, Integer> map, int[] keys) {
        long acc = 0;
        for (int k : keys) {
            Integer v = map.get(k);
            acc += (v == null) ? 0 : v;
        }
        return acc;
    }

    static BenchResult timeFull(String name, Runnable r) {
        for (int i = 0; i < WARMUP; i++) {
            r.run();
        }
        long[] ns = new long[SAMPLES];
        long checksum = 0;
        for (int i = 0; i < SAMPLES; i++) {
            long t0 = System.nanoTime();
            r.run();
            ns[i] = System.nanoTime() - t0;
        }
        java.util.Arrays.sort(ns);
        double ms = ns[SAMPLES / 2] / 1_000_000.0;
        System.out.printf(
                "BENCH=%s JVM_MEDIAN_MS=%.3f JVM_P99_NS=%d%n",
                name, ms, ns[(int) (SAMPLES * 0.99) - 1]);
        return new BenchResult(ms);
    }

    static class BenchResult {
        final double ms;

        BenchResult(double ms) {
            this.ms = ms;
        }
    }

    static final byte[] CRC_BUF = new byte[1024 * 1024];
    static final byte[] ORDER_BUF = new byte[200];
    static final byte[] BRANCH_BUF = new byte[1024 * 1024];

    static {
        payload1m(CRC_BUF);
        payload1m(BRANCH_BUF);
        new Random(SEED ^ 0x50524F44L).nextBytes(ORDER_BUF);
    }

    static final HashMap<Integer, Integer> MAP = buildMap();
    static final int[] KEYS = lookupKeys();
    static long orderAcc = 0;
    static long crcAcc = 0;

    public static void main(String[] args) {
        timeFull("crc32_checked", () -> crcAcc = crc32Checked(CRC_BUF));
        System.out.println("CHECKSUM_crc32_checked=" + crcAcc);
        timeFull("crc32_bulk", () -> crcAcc = crc32Bulk(CRC_BUF));
        System.out.println("CHECKSUM_crc32_bulk=" + crcAcc);

        timeFull("order50_checked", () -> {
            long a = 0;
            for (int i = 0; i < 50_000; i++) {
                a ^= parseOrderChecked(ORDER_BUF);
            }
            orderAcc = a;
        });
        System.out.println("CHECKSUM_order50_checked=" + orderAcc);

        timeFull("order50_buffer", () -> {
            long a = 0;
            for (int i = 0; i < 50_000; i++) {
                a ^= parseOrderBuffer(ORDER_BUF);
            }
            orderAcc = a;
        });
        System.out.println("CHECKSUM_order50_buffer=" + orderAcc);

        timeFull("branch_heavy", () -> {
            long a = branchChecked(BRANCH_BUF);
            orderAcc = a;
        });
        System.out.println("CHECKSUM_branch_heavy=" + orderAcc);

        timeFull("hash_lookup", () -> {
            long a = lookup(MAP, KEYS);
            orderAcc = a;
        });
        System.out.println("CHECKSUM_hash_lookup=" + orderAcc);
    }
}