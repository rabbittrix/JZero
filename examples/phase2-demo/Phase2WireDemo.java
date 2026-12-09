// Phase 2: map external payload bytes into a JZero int[] view (no wire literal in bind path).
@JZeroService
public class Phase2WireDemo {

  public static int sum(@ZeroCopy int[] arr) {
    int total = 0;
    for (int i = 0; i < arr.length; i = i + 1) {
      total = total + arr[i];
    }
    return total;
  }

  @ArenaScope
  public static void main(String[] args) {
    int[] payload = new int[] { 1, 2, 3, 4, 5 };
    int payloadAddr = JZeroBuffers.addressOfElements(payload);
    int[] wire = JZeroBuffers.bindFromAddress(payloadAddr, 20);
    int direct = sum(payload);
    int bound = sum(wire);
    if (direct == 15 && bound == 15) {
      System.out.println("Phase 2 wire bind ok");
    } else {
      System.out.println("Phase 2 wire fail");
    }
  }
}