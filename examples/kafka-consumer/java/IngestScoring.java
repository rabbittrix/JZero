// AOT library for the Rust ingest host (no `main` — link `IngestScoring_score` / `_action`).
// Keep scoring logic in sync with `IngestHotPath.java` (`ingest-demo match` guards the contract).
@JZeroService
public class IngestScoring {

  public static int smoke() {
    return 42;
  }

  public static int runGolden() {
    int[] golden = new int[] { 1246189617, 42, 275000, 3, 1 };
    return score(golden);
  }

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

}