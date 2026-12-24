// Synthetic checks for com.tyranor.next.minori.MinoriSaveDir. Pure Java, no JUnit:
//   javac -encoding UTF-8 -d <out-dir> -sourcepath android/app/src/main/java android/tests/MinoriSaveDirTest.java
//   java -cp <out-dir> MinoriSaveDirTest <work-dir>
import com.tyranor.next.minori.MinoriSaveDir;
import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;

public final class MinoriSaveDirTest {
    private static final long OLD = 1_600_000_000_000L, MID = 1_650_000_000_000L, NEW = 1_700_000_000_000L;
    private static int checks;
    private static File work;

    public static void main(String[] args) throws IOException {
        if (args.length != 1 || args[0].trim().isEmpty()) {
            System.err.println("usage: MinoriSaveDirTest <work-dir>");
            System.exit(2);
        }
        work = new File(args[0], "save-dir-" + Long.toHexString(System.nanoTime()));
        if (!work.mkdirs()) throw new IOException("test directory must be new");
        try {
            newDirectory();
            reusesOtherCase();
            migratesOnceWithoutOverwriting();
            retriesInterruptedMigration();
            fallsBackAndMerges();
            fallbackKeepsBothSidesOfAConflict();
            retriesInterruptedMerge();
            movedGameKeepsSaves();
            readOnlyDirectory();
            rejectsEscapingLinks();
            System.out.println("MinoriSaveDirTest: " + checks + " checks passed");
        } finally {
            delete(work);
        }
    }

    private static void newDirectory() throws IOException {
        File game = dir("new/game"), own = dir("new/private");
        put(game, "savedata/original.sav", "pc", OLD);
        File save = MinoriSaveDir.resolve(game);
        check(save.equals(new File(game.getCanonicalFile(), "savedata/Minori")), "default path");
        check(save.list().length == 0, "probe removed");
        check(MinoriSaveDir.sync(own, save) == 0 && own.list().length == 0, "nothing to migrate");
        same(game, "savedata/original.sav", "pc");
    }

    private static void reusesOtherCase() throws IOException {
        File game = dir("case/game");
        put(game, "SaveData/MINORI/eden0001.sav", "x", OLD);
        File save = MinoriSaveDir.resolve(game);
        check(save.getName().equals("MINORI") && save.getParentFile().getName().equals("SaveData"), "existing case");
        check(game.list().length == 1, "no second directory");
    }

    private static void migratesOnceWithoutOverwriting() throws IOException {
        File game = dir("once/game"), own = dir("once/private");
        File save = MinoriSaveDir.resolve(game);
        put(save, "EDEN0001.SAV", "current", MID);
        put(own, "userdata/eden0001.sav", "legacy", NEW);
        put(own, "userdata/eden0002.sav", "two", OLD);
        put(own, "userdata/readflags.bin", "flags", OLD);
        put(own, "userdata/settings.tsv.tmp", "partial", OLD);
        put(own, "userdata/.cache/movie", "cache", OLD);
        check(MinoriSaveDir.sync(own, save) == 2, "two missing files");
        same(save, "EDEN0001.SAV", "current");
        same(save, "eden0002.sav", "two");
        same(save, "readflags.bin", "flags");
        check(Math.abs(new File(save, "eden0002.sav").lastModified() - OLD) <= 2000, "time kept");
        check(save.list().length == 3, "no cache or temporary files");
        same(own, "userdata/eden0001.sav", "legacy");
        same(own, "userdata/eden0002.sav", "two");
        check(new File(own, MinoriSaveDir.MARKER).isFile(), "marker is private");
        check(new File(save, "eden0002.sav").delete(), "player deletes a save");
        check(MinoriSaveDir.sync(own, save) == 0, "second launch copies nothing");
        check(!new File(save, "eden0002.sav").exists(), "deleted save stays deleted");
    }

    private static void retriesInterruptedMigration() throws IOException {
        File game = dir("retry/game"), own = dir("retry/private");
        File save = MinoriSaveDir.resolve(game);
        put(own, "userdata/eden0001.sav", "one", OLD);
        put(own, "userdata/eden0002.sav", "two", OLD);
        // A killed process left a partial temporary; a directory in the way makes the other copy fail.
        put(save, ".eden0001.sav.tyn-migrate.tmp", "on", NEW);
        put(save, ".eden0002.sav.tyn-migrate.tmp/blocker", "", NEW);
        fails(() -> MinoriSaveDir.sync(own, save), "blocked copy");
        check(!new File(own, MinoriSaveDir.MARKER).exists(), "no marker after a failure");
        check(!new File(save, "eden0002.sav").exists(), "no partial save");
        same(save, "eden0001.sav", "one");
        delete(new File(save, ".eden0002.sav.tyn-migrate.tmp"));
        put(save, "eden0001.sav", "played", NEW);
        check(MinoriSaveDir.sync(own, save) == 1, "only the missing file on retry");
        same(save, "eden0001.sav", "played");
        same(save, "eden0002.sav", "two");
        check(save.list().length == 2, "no temporary files left");
        check(new File(own, MinoriSaveDir.MARKER).isFile(), "marker after success");
    }

    private static void fallsBackAndMerges() throws IOException {
        File game = dir("fallback/game"), own = dir("fallback/private");
        put(game, "savedata", "a file in the way", OLD);
        put(own, "userdata/eden0001.sav", "legacy", OLD);
        put(own, "fallback.new/junk.sav", "interrupted", OLD);
        fails(() -> MinoriSaveDir.resolve(game), "file in the way");
        File fallback = MinoriSaveDir.prepareFallback(own, game);
        check(fallback.equals(new File(own, "fallback")) && fallback.list().length == 1, "fallback starts from legacy");
        same(fallback, "eden0001.sav", "legacy");
        put(fallback, "eden0001.sav", "progress", NEW);
        put(fallback, "eden0002.sav", "extra", NEW);
        same(MinoriSaveDir.prepareFallback(own, game), "eden0001.sav", "progress");
        same(own, "userdata/eden0001.sav", "legacy");
        same(game, "savedata", "a file in the way");

        check(new File(game, "savedata").delete(), "writable again");
        File save = MinoriSaveDir.resolve(game);
        check(MinoriSaveDir.sync(own, save) == 2, "fallback saves merged");
        same(save, "eden0001.sav", "progress");
        same(save, "eden0002.sav", "extra");
        check(!fallback.exists() && !new File(own, "fallback.merged").exists(), "fallback retired");
        check(new File(save, "eden0002.sav").delete(), "player deletes a save");
        check(MinoriSaveDir.sync(own, save) == 0 && save.list().length == 1, "nothing comes back");
    }

    private static void fallbackKeepsBothSidesOfAConflict() throws IOException {
        File game = dir("conflict/game"), own = dir("conflict/private");
        File save = MinoriSaveDir.resolve(game);
        put(own, "userdata/eden0009.sav", "deleted long ago", OLD);
        put(own, MinoriSaveDir.MARKER, "1", OLD);
        put(save, "eden0001.sav", "a", OLD);
        put(save, "eden0002.sav", "b", OLD);
        put(save, "eden0003.sav", "c", OLD);
        File fallback = MinoriSaveDir.prepareFallback(own, game);
        check(fallback.list().length == 3, "seeded from the game directory, not from migrated legacy saves");
        put(fallback, "eden0001.sav", "a-fallback", NEW);
        put(fallback, "eden0002.sav", "b-fallback", MID);
        put(save, "eden0002.sav", "b-game", NEW);
        check(MinoriSaveDir.sync(own, save) == 1, "newer fallback file wins");
        same(save, "eden0001.sav", "a-fallback");
        same(save, "eden0002.sav", "b-game");
        same(save, "eden0003.sav", "c");
        File backup = new File(save, MinoriSaveDir.BACKUP);
        check(backup.list().length == 2, "only real conflicts are backed up");
        same(backup, OLD + "-eden0001.sav", "a");
        same(backup, MID + "-eden0002.sav", "b-fallback");
    }

    private static void retriesInterruptedMerge() throws IOException {
        File game = dir("merge/game"), own = dir("merge/private");
        File save = MinoriSaveDir.resolve(game);
        put(save, "eden0001.sav", "old", OLD);
        put(own, "fallback/eden0001.sav", "new", NEW);
        put(own, "fallback/eden0002.sav", "two", NEW);
        put(save, ".eden0002.sav.tyn-migrate.tmp/blocker", "", NEW);
        fails(() -> MinoriSaveDir.sync(own, save), "blocked merge");
        same(own, "fallback/eden0002.sav", "two");
        delete(new File(save, ".eden0002.sav.tyn-migrate.tmp"));
        MinoriSaveDir.sync(own, save);
        same(save, "eden0001.sav", "new");
        same(save, "eden0002.sav", "two");
        check(new File(save, MinoriSaveDir.BACKUP).list().length == 1, "one backup after the retry");
    }

    private static void movedGameKeepsSaves() throws IOException {
        File game = dir("move/game");
        put(MinoriSaveDir.resolve(game), "eden0001.sav", "one", OLD);
        File moved = new File(work, "move/renamed");
        Files.move(game.toPath(), moved.toPath());
        File save = MinoriSaveDir.resolve(moved);
        MinoriSaveDir.sync(dir("move/other-key"), save);
        same(save, "eden0001.sav", "one");
    }

    private static void readOnlyDirectory() throws IOException {
        File game = dir("readonly/game"), own = dir("readonly/private");
        File save = MinoriSaveDir.resolve(game);
        put(save, "eden0001.sav", "one", OLD);
        save.setWritable(false, false);
        try {
            if (Files.isWritable(save.toPath())) {
                System.out.println("skipped: read-only directories are not enforced here");
                return;
            }
            fails(() -> MinoriSaveDir.resolve(game), "read-only save directory");
            same(MinoriSaveDir.prepareFallback(own, game), "eden0001.sav", "one");
        } finally {
            save.setWritable(true, false);
        }
    }

    private static void rejectsEscapingLinks() throws IOException {
        File outside = dir("link/outside"), one = dir("link/one"), two = dir("link/two/savedata").getParentFile();
        File dangling = dir("link/dangling"), inside = dir("link/inside/data").getParentFile();
        try {
            link(one, "savedata", outside.toPath());
        } catch (IOException | UnsupportedOperationException e) {
            System.out.println("skipped: symbolic links are unavailable here");
            return;
        }
        link(two, "savedata/Minori", outside.toPath());
        link(dangling, "savedata", new File(work, "link/missing").toPath());
        link(inside, "savedata", new File(inside, "data").toPath());
        for (File game : new File[] {one, two, dangling}) {
            try {
                MinoriSaveDir.resolve(game);
                throw new AssertionError("escape accepted: " + game);
            } catch (MinoriSaveDir.EscapeException expected) {
                checks++;
            }
        }
        check(outside.list().length == 0, "nothing written outside");
        check(MinoriSaveDir.resolve(inside).isDirectory(), "link inside the game is fine");
    }

    private interface Action { void run() throws IOException; }

    private static void fails(Action action, String what) {
        try {
            action.run();
        } catch (IOException expected) {
            check(!(expected instanceof MinoriSaveDir.EscapeException), what + " is not an escape");
            return;
        }
        throw new AssertionError("should fail: " + what);
    }

    private static void link(File parent, String name, Path target) throws IOException {
        Files.createSymbolicLink(new File(parent, name).toPath(), target.toAbsolutePath());
    }

    private static File dir(String path) throws IOException {
        File result = new File(work, path);
        Files.createDirectories(result.toPath());
        return result;
    }

    private static void put(File parent, String path, String text, long time) throws IOException {
        File file = new File(parent, path);
        Files.createDirectories(file.getParentFile().toPath());
        Files.write(file.toPath(), text.getBytes(StandardCharsets.UTF_8));
        if (!file.setLastModified(time)) throw new IOException("cannot set time: " + file);
    }

    private static void same(File parent, String path, String text) throws IOException {
        byte[] bytes = Files.readAllBytes(new File(parent, path).toPath());
        check(new String(bytes, StandardCharsets.UTF_8).equals(text), path + " should be " + text);
    }

    private static void check(boolean ok, String what) {
        if (!ok) throw new AssertionError(what);
        checks++;
    }

    private static void delete(File file) {
        if (!Files.isSymbolicLink(file.toPath())) {
            File[] children = file.listFiles();
            if (children != null) for (File child : children) delete(child);
        }
        file.delete();
    }
}
