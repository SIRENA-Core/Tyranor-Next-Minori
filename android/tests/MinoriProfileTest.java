// Synthetic checks for com.tyranor.next.minori.MinoriProfile. Pure Java, no JUnit:
// every assertion is a local check so this runs on a plain JVM.
//
//   javac -d <out-dir> -sourcepath android/app/src/main/java android/tests/MinoriProfileTest.java
//   java -cp <out-dir> MinoriProfileTest <work-dir>
//
// The work directory is supplied at run time and must be writable: the test creates one
// game directory inside it, writes a synthetic scr.paz there, and removes both afterwards.
import com.tyranor.next.minori.MinoriProfile;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.Arrays;
import java.util.Locale;

public final class MinoriProfileTest {
    // Device-side shape only; no machine path is assumed anywhere in this file.
    private static final String SYNTHETIC_PATH = "/storage/emulated/0/synthetic-eden";
    private static int checks;

    public static void main(String[] args) throws IOException {
        if (args.length != 1 || args[0] == null || args[0].trim().isEmpty()) {
            System.err.println("usage: MinoriProfileTest <work-dir>");
            System.exit(2);
            return;
        }
        File work = new File(args[0]);
        if (!work.isDirectory() && !work.mkdirs()) {
            System.err.println("work directory is not usable: " + work);
            System.exit(3);
            return;
        }
        File gameDir = new File(work, "synthetic-eden-game");
        if (!gameDir.mkdir()) throw new IOException("test directory must be new");
        File scr = new File(gameDir, "scr.paz");
        try {
            headerChecks();
            explicitChecks();
            fallbackChecks();
            writeFile(scr, header("eden_main", 0xaa));
            String autoEden = MinoriProfile.resolve("auto", gameDir);
            String nullEden = MinoriProfile.resolve(null, gameDir);
            String emptyEden = MinoriProfile.resolve("", gameDir);
            equal("auto derives eden", "eden", autoEden);
            equal("null derives the same value as auto", autoEden, nullEden);
            equal("empty derives the same value as auto", autoEden, emptyEden);
            equal("derive() agrees with resolve() on the same header", autoEden, MinoriProfile.derive(readFile(scr)));
            equal("auto keeps the old eden GAME_KEY",
                gameKey("eden", SYNTHETIC_PATH), gameKey(autoEden, SYNTHETIC_PATH));
            equal("the persisted eden header is the one that was written", "eden_main", readPrefix(scr));
            writeFile(scr, header("perseus", 0x87));
            equal("a perseus archive resolves to perseus", "perseus", MinoriProfile.resolve(null, gameDir));
            equal("an explicit profile wins over the archive",
                "unknown_profile", MinoriProfile.resolve("unknown_profile", gameDir));
            writeFile(scr, header("future_minori", 0x42));
            equal("an unknown future work is not rejected",
                "future_minori", MinoriProfile.resolve("auto", gameDir));
            File missing = new File(work, "synthetic-missing-game");
            checks++;
            try {
                MinoriProfile.resolve(null, missing);
                throw new AssertionError("missing scr.paz must report a readable error");
            } catch (IllegalArgumentException expected) {
                check("missing archive explains the cause", expected.getMessage().contains("scr.paz"));
            }
        } finally {
            cleanup(scr, gameDir);
        }
        System.out.println("MinoriProfileTest: " + checks + " checks passed");
    }

    private static void headerChecks() {
        equal("eden_main normalises to eden", "eden", MinoriProfile.derive(header("eden_main", 0xaa)));
        equal("eden_PlusMosaic normalises to eden", "eden", MinoriProfile.derive(header("eden_PlusMosaic", 0x87)));
        equal("perseus normalises to perseus", "perseus", MinoriProfile.derive(header("perseus", 0x87)));
        equal("an unknown future work keeps its own profile",
            "future_minori", MinoriProfile.derive(header("future_minori", 0x42)));
        equal("a mixed case future prefix is lowercased",
            "supiparastory01", MinoriProfile.derive(header("Supipara Story #01", 0x42)));
        equal("the derived eden profile gives the same GAME_KEY as the literal one",
            gameKey("eden", SYNTHETIC_PATH), gameKey(MinoriProfile.derive(header("eden_main", 0xaa)), SYNTHETIC_PATH));
    }

    private static void explicitChecks() {
        equal("an unknown explicit profile is kept verbatim",
            "unknown_profile", MinoriProfile.explicitProfile("unknown_profile"));
        equal("a one character profile is accepted", "e", MinoriProfile.explicitProfile("e"));
        check("auto is not an explicit profile", MinoriProfile.explicitProfile("auto") == null);
        check("null is not an explicit profile", MinoriProfile.explicitProfile(null) == null);
        check("empty is not an explicit profile", MinoriProfile.explicitProfile("") == null);
        check("a 64 character profile is accepted", MinoriProfile.isProfileName(repeat('a', 64)));
        check("a 65 character profile is refused", !MinoriProfile.isProfileName(repeat('a', 65)));
        reject("../game");
        reject("../../profile");
        reject("eden/main");
        reject("Eden");
        reject("eden main");
        reject("eden.profile");
        reject("-eden");
        reject("_eden");
        reject(repeat('a', 65));
    }

    private static void fallbackChecks() {
        byte[] zeroed = garbage(0x00);
        byte[] filled = garbage(0x80);
        String zeroedProfile = MinoriProfile.derive(zeroed);
        String filledProfile = MinoriProfile.derive(filled);
        check("an unusable header falls back to paz-: " + zeroedProfile,
            zeroedProfile.startsWith(MinoriProfile.FALLBACK_PREFIX) && MinoriProfile.isProfileName(zeroedProfile));
        equal("the fallback is 16 characters wide", 16, zeroedProfile.length());
        equal("the same header gives the same fallback", zeroedProfile, MinoriProfile.derive(zeroed));
        check("different raw headers give different fallbacks",
            !zeroedProfile.equals(filledProfile));
        equal("a truncated header still resolves stably",
            MinoriProfile.derive(new byte[0]), MinoriProfile.derive(new byte[0]));
        equal("derive() and fallback() agree on the raw prefix",
            MinoriProfile.fallback(Arrays.copyOf(zeroed, 32)), zeroedProfile);
    }

    /** A 36 byte header: NUL padded prefix, index size 48, every byte XORed with {@code xor}. */
    private static byte[] header(String prefix, int xor) {
        byte[] plain = new byte[36];
        byte[] text = prefix.getBytes(StandardCharsets.US_ASCII);
        System.arraycopy(text, 0, plain, 0, text.length);
        plain[32] = 48; // index size; its high byte stays zero so byte 35 carries the xor key
        byte[] raw = new byte[36];
        for (int i = 0; i < raw.length; i++) {
            raw[i] = (byte) (plain[i] ^ xor);
        }
        return raw;
    }

    private static byte[] garbage(int fill) {
        byte[] raw = new byte[36];
        Arrays.fill(raw, (byte) fill);
        return raw;
    }

    private static String readPrefix(File scr) throws IOException {
        byte[] raw = readFile(scr);
        int xor = raw[35] & 255;
        StringBuilder text = new StringBuilder();
        for (int i = 0; i < 32; i++) {
            int value = (raw[i] ^ xor) & 255;
            if (value == 0) {
                break;
            }
            text.append((char) value);
        }
        return text.toString();
    }

    /** The GAME_KEY formula: SHA-256(profile NUL canonical path), first 12 bytes as hex. */
    private static String gameKey(String profile, String path) {
        try {
            byte[] digest = MessageDigest.getInstance("SHA-256")
                .digest((profile + "\0" + path).getBytes(StandardCharsets.UTF_8));
            StringBuilder key = new StringBuilder();
            for (int i = 0; i < 12; i++) {
                key.append(String.format(Locale.ROOT, "%02x", digest[i] & 255));
            }
            return key.toString();
        } catch (Exception error) {
            throw new IllegalStateException("SHA-256 is unavailable", error);
        }
    }

    private static void reject(String value) {
        checks++;
        try {
            MinoriProfile.explicitProfile(value);
        } catch (IllegalArgumentException expected) {
            return;
        }
        throw new AssertionError("an invalid explicit profile was accepted: " + value);
    }

    private static void check(String label, boolean condition) {
        checks++;
        if (!condition) {
            throw new AssertionError(label);
        }
    }

    private static void equal(String label, String expected, String actual) {
        check(label + " (expected " + expected + ", got " + actual + ")", expected.equals(actual));
    }

    private static void equal(String label, int expected, int actual) {
        check(label + " (expected " + expected + ", got " + actual + ")", expected == actual);
    }

    private static String repeat(char c, int count) {
        StringBuilder text = new StringBuilder(count);
        for (int i = 0; i < count; i++) {
            text.append(c);
        }
        return text.toString();
    }

    private static void writeFile(File path, byte[] bytes) throws IOException {
        try (FileOutputStream out = new FileOutputStream(path)) {
            out.write(bytes);
        }
    }

    private static byte[] readFile(File path) throws IOException {
        byte[] buffer = new byte[(int) path.length()];
        int offset = 0;
        try (InputStream in = new FileInputStream(path)) {
            while (offset < buffer.length) {
                int read = in.read(buffer, offset, buffer.length - offset);
                if (read <= 0) {
                    break;
                }
                offset += read;
            }
        }
        return offset == buffer.length ? buffer : Arrays.copyOf(buffer, offset);
    }

    /** Removes only what this test created: its scr.paz and its own now empty directory. */
    private static void cleanup(File scr, File gameDir) {
        if (scr.exists() && !scr.delete()) {
            System.err.println("could not remove " + scr.getName());
        }
        String[] left = gameDir.list();
        if (left == null) {
            return;
        }
        if (left.length != 0) {
            System.err.println("directory is not empty, leaving it in place: " + gameDir.getName());
            return;
        }
        if (!gameDir.delete()) {
            System.err.println("could not remove directory " + gameDir.getName());
        }
    }
}
