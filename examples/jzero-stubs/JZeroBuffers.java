/** Compiler intrinsics (Phase 2). Resolved by codegen, not the JVM. */
public final class JZeroBuffers {
  private JZeroBuffers() {}

  public static int addressOfElements(int[] arrayWithHeader) {
    throw new UnsupportedOperationException("AOT only");
  }

  public static int[] bindFromAddress(long address, int byteLength) {
    throw new UnsupportedOperationException("AOT only");
  }
}