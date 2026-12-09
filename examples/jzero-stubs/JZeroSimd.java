/** Compiler intrinsics (Phase 3). Resolved by codegen, not the JVM. */
public final class JZeroSimd {
  private JZeroSimd() {}

  public static int vectorSum(int[] arr) {
    throw new UnsupportedOperationException("AOT only");
  }
}