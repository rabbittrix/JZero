// Phase 3: Cranelift speed opts + SIMD vectorSum vs scalar loop.
@JZeroService
public class Phase3SumBench {

  public static int scalarSum(@ZeroCopy int[] arr) {
    int total = 0;
    for (int i = 0; i < arr.length; i = i + 1) {
      total = total + arr[i];
    }
    return total;
  }

  @ArenaScope
  public static void main(String[] args) {
    int n = 512;
    int[] data = new int[n];
    for (int i = 0; i < n; i = i + 1) {
      data[i] = 1;
    }
    int scalar = scalarSum(data);
    int simd = JZeroSimd.vectorSum(data);
    if (scalar == 512 && simd == 512) {
      System.out.println("Phase 3 simd ok");
    } else {
      System.out.println("Phase 3 simd fail");
    }
  }
}