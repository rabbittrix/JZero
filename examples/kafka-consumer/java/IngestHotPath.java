// Fixed 20-byte wire record as five little-endian int32 words (Phase 1b AOT).
// See examples/kafka-consumer/README.md for layout and the Kafka demo.
@JZeroService
public class IngestHotPath {

  // magic decimal for 0x4A5A3031 ("JZ01")
  public static int score(@ZeroCopy int[] record) {
    if (record.length < 5) {
      return -1;
    }
    if (record[0] != 1246189617) {
      return -1;
    }
    if (record[4] != 1) {
      return -1;
    }
    int account = record[1];
    int amount = record[2];
    int flags = record[3];

    int risk = 0;
    if (amount > 250000) {
      risk = risk + 40;
    } else {
      if (amount > 50000) {
        risk = risk + 15;
      }
    }
    if (flags % 2 == 1) {
      risk = risk + 35;
    }
    if ((flags / 2) % 2 == 1) {
      risk = risk + 25;
    }
    if ((flags / 4) % 2 == 1) {
      risk = risk + 10;
    }
    risk = risk + (account % 97);
    if (risk > 100) {
      risk = 100;
    }
    return risk;
  }

  public static int action(int score) {
    if (score < 0) {
      return 2;
    }
    if (score >= 85) {
      return 2;
    }
    if (score >= 55) {
      return 1;
    }
    return 0;
  }

  public static void main(String[] args) {
    int[] golden = new int[] { 1246189617, 42, 275000, 3, 1 };
    int s = score(golden);
    int a = action(s);
    if (s == 100 && a == 2) {
      System.out.println("IngestHotPath native golden ok");
    } else {
      System.out.println("IngestHotPath mismatch");
    }
  }
}