@JZeroService
public class Phase1Demo {
    public static int sum(@ZeroCopy int[] arr) {
        int total = 0;
        for (int i = 0; i < arr.length; i = i + 1) {
            total = total + arr[i];
        }
        return total;
    }

    public static void main(String[] args) {
        int[] nums = new int[] { 1, 2, 3, 4 };
        int s = sum(nums);
        if (s == 10) {
            System.out.println("Phase 1b ok");
        } else {
            System.out.println("Phase 1b fail");
        }
    }
}