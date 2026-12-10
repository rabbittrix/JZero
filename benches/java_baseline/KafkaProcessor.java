public class KafkaProcessor {
    public static int extractOrderId(byte[] payload, int offset) {
        int b0 = payload[offset] & 0xFF;
        int b1 = payload[offset + 1] & 0xFF;
        int b2 = payload[offset + 2] & 0xFF;
        int b3 = payload[offset + 3] & 0xFF;
        return (b0 << 24) | (b1 << 16) | (b2 << 8) | b3;
    }

    public static void main(String[] args) {
        byte[] payload = new byte[10_000_000];
        for (int i = 0; i < payload.length; i++) {
            payload[i] = (byte) (i & 0xFF);
        }
        long start = System.nanoTime();
        long sum = 0;
        for (int i = 0; i < payload.length - 3; i += 4) {
            sum += extractOrderId(payload, i);
        }
        long end = System.nanoTime();
        System.out.println("JVM_TIME_MS=" + (end - start) / 1_000_000);
        System.out.println("JVM_SUM=" + sum);
        System.out.println("JVM_OPS=" + ((payload.length - 3) / 4));
    }
}