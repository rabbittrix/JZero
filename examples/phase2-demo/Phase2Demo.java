// Phase 2: @ArenaScope bump allocation + @ZeroCopy int[] views (no heap).
@JZeroService
public class Phase2Demo {

  public static int sum(@ZeroCopy int[] arr) {
    int total = 0;
    for (int i = 0; i < arr.length; i = i + 1) {
      total = total + arr[i];
    }
    return total;
  }

  @ArenaScope
  public static void main(String[] args) {
    int[] a = new int[] { 1, 2, 3, 4 };
    int[] b = new int[] { 5, 6, 7, 8 };
    int sa = sum(a);
    int sb = sum(b);
    if (sa == 10 && sb == 26) {
      System.out.println("Phase 2 arena ok");
    } else {
      System.out.println("Phase 2 fail");
    }
  }
}