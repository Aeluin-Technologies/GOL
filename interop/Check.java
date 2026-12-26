import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.concurrent.TimeUnit;

/** Exercise the Rust codec via the same byte vectors as Python. */
final class Check {
    public static void main(String[] args) throws Exception {
        for (String line : Files.readAllLines(Path.of("interop/scalars.tsv"))) {
            String[] fields = line.split("\t");
            byte[] data = fields[1].equals("-") ? new byte[0] : HexFormat.of().parseHex(fields[1]);
            int status = Integer.parseInt(fields[2]);
            Process child = new ProcessBuilder(args[0], fields[0]).start();
            try {
                try (var input = child.getOutputStream()) {
                    input.write(data);
                }
                if (!child.waitFor(10, TimeUnit.SECONDS) || child.exitValue() != status
                        || child.getErrorStream().read() != -1
                        || !Arrays.equals(child.getInputStream().readAllBytes(),
                                status == 0 ? data : new byte[0])) {
                    throw new IllegalStateException("scalar mismatch for " + fields[0]);
                }
            } finally {
                child.destroyForcibly();
            }
        }
    }
}
