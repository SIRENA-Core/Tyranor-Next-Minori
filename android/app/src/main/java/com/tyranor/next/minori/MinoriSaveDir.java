package com.tyranor.next.minori;

import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.nio.ByteBuffer;
import java.nio.channels.FileChannel;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.nio.file.StandardOpenOption;
import java.util.Arrays;
import java.util.HashMap;
import java.util.Locale;
import java.util.Map;

/**
 * 存档目录：默认 {@code <游戏根目录>/savedata/Minori/}，写不了时临时用宿主私有目录。
 *
 * <p>私有目录 {@code games/<GAME_KEY>/} 下：{@code userdata/} 是旧版存档，只读不改；
 * {@code fallback/} 是回退期间的存档，合并回游戏目录后删除；标记文件表示旧档已迁移。
 * 除 {@link #resolve} 外，调用时游戏进程必须已经退出。
 */
public final class MinoriSaveDir {
    static final String[] DIR_NAMES = {"savedata", "Minori"};
    public static final String LEGACY = "userdata";
    public static final String FALLBACK = "fallback";
    public static final String MARKER = "migrated-to-game-dir";
    /** 合并回退存档时，同名旧文件的备份位置（在存档目录内）。 */
    public static final String BACKUP = "backup";
    private static final String TEMP_SUFFIX = ".tyn-migrate.tmp";
    private static final String PROBE = ".tyn-probe" + TEMP_SUFFIX;

    /** 存档路径经符号链接离开了游戏目录：拒绝使用，也不回退。 */
    public static final class EscapeException extends IOException {
        EscapeException(String message) { super(message); }
    }

    private MinoriSaveDir() {}

    /** 找到或创建存档目录并确认可写。抛出其他 IOException 时可以回退。 */
    public static File resolve(File gameRoot) throws IOException {
        Path dir = locate(gameRoot, true);
        Path probe = dir.resolve(PROBE);
        try {
            Files.write(probe, new byte[] {0});
        } catch (SecurityException e) {
            throw new IOException(e);
        } finally {
            deleteQuietly(probe);
        }
        return dir.toFile();
    }

    /**
     * 开始写游戏目录前调用：先并回回退期间的存档，否则把旧版存档中缺少的文件复制过去。
     * 任何一步失败都抛异常且不写标记，下次可以从头重来。返回复制的文件数。
     */
    public static int sync(File privateDir, File saveDir) throws IOException {
        cleanTemporary(saveDir);
        File marker = new File(privateDir, MARKER);
        File fallback = new File(privateDir, FALLBACK);
        int copied = 0;
        if (fallback.isDirectory()) {
            // 回退目录建立时已包含旧版存档，合并后不必再迁移。
            copied = mergeFallback(fallback, saveDir);
            writeMarker(marker);
            retire(fallback);
        } else if (!marker.isFile()) {
            File legacy = new File(privateDir, LEGACY);
            if (legacy.isDirectory()) {
                copied = copyMissing(legacy, saveDir);
                writeMarker(marker);
            }
        }
        deleteTree(retired(fallback));
        deleteTree(staging(privateDir));
        return copied;
    }

    /**
     * 游戏目录写不了时的存档目录。首次建立时带上游戏目录里还读得到的存档和未迁移的旧档，
     * 让玩家接着玩；备齐后才改名生效，中断不会留下半份。
     */
    public static File prepareFallback(File privateDir, File gameRoot) throws IOException {
        File fallback = new File(privateDir, FALLBACK);
        if (fallback.isDirectory()) return fallback;
        File staging = staging(privateDir);
        deleteTree(staging);
        Files.createDirectories(staging.toPath());
        try {
            copyMissing(locate(gameRoot, false).toFile(), staging);
        } catch (EscapeException e) {
            throw e;
        } catch (IOException ignored) {
            // 游戏目录读不全也照常回退，恢复后按文件合并，不会丢掉那边的存档。
        }
        File legacy = new File(privateDir, LEGACY);
        if (!new File(privateDir, MARKER).isFile() && legacy.isDirectory()) {
            copyMissing(legacy, staging);
        }
        Files.move(staging.toPath(), fallback.toPath(), StandardCopyOption.ATOMIC_MOVE);
        return fallback;
    }

    private static Path locate(File gameRoot, boolean create) throws IOException {
        Path root = gameRoot.toPath().toRealPath();
        Path current = root;
        for (String name : DIR_NAMES) {
            Path next = findIgnoringCase(current, name);
            if (next == null) {
                next = current.resolve(name);
                if (create && !Files.exists(next, LinkOption.NOFOLLOW_LINKS)) createDirectory(next);
            }
            Path real;
            try {
                real = next.toRealPath();
            } catch (IOException e) {
                if (Files.isSymbolicLink(next)) throw new EscapeException("unresolvable link: " + next);
                throw e;
            }
            if (!real.startsWith(root) || real.equals(root)) throw new EscapeException("outside game: " + next);
            if (!Files.isDirectory(real)) throw new IOException("not a directory: " + next);
            current = real;
        }
        return current;
    }

    private static void createDirectory(Path dir) throws IOException {
        try {
            Files.createDirectory(dir);
        } catch (SecurityException e) {
            throw new IOException(e);
        }
    }

    private static Path findIgnoringCase(Path parent, String name) {
        String[] entries = parent.toFile().list();
        if (entries == null) return null;
        Arrays.sort(entries);
        String match = null;
        for (String entry : entries) {
            if (entry.equals(name)) return parent.resolve(entry);
            if (match == null && entry.equalsIgnoreCase(name)) match = entry;
        }
        return match == null ? null : parent.resolve(match);
    }

    private static int copyMissing(File from, File to) throws IOException {
        Map<String, File> existing = byLowerName(to);
        IOException failure = null;
        int copied = 0;
        for (File source : saveFiles(from)) {
            if (existing.containsKey(lower(source))) continue;
            try {
                copyAtomically(source, new File(to, source.getName()));
                copied++;
            } catch (IOException | SecurityException e) {
                failure = collect(failure, source, e);
            }
        }
        if (failure != null) throw failure;
        return copied;
    }

    /** 内容不同时保留较新的一份，另一份放进 backup/，两边的进度都不会丢。 */
    private static int mergeFallback(File from, File to) throws IOException {
        Map<String, File> existing = byLowerName(to);
        IOException failure = null;
        int copied = 0;
        for (File source : saveFiles(from)) {
            try {
                File target = existing.get(lower(source));
                if (target == null) {
                    copyAtomically(source, new File(to, source.getName()));
                    copied++;
                } else if (!target.isFile()) {
                    throw new IOException("not a file: " + target);
                } else if (!sameContent(source, target)) {
                    boolean newer = source.lastModified() >= target.lastModified();
                    backUp(newer ? target : source, new File(to, BACKUP));
                    if (newer) {
                        copyAtomically(source, target);
                        copied++;
                    }
                }
            } catch (IOException | SecurityException e) {
                failure = collect(failure, source, e);
            }
        }
        if (failure != null) throw failure;
        return copied;
    }

    private static void backUp(File file, File directory) throws IOException {
        Files.createDirectories(directory.toPath());
        String base = file.lastModified() + "-" + file.getName();
        for (int n = 0; ; n++) {
            File target = new File(directory, n == 0 ? base : n + "-" + base);
            if (!target.exists()) {
                copyAtomically(file, target);
                return;
            }
            // 上次合并中断前已经备份过。
            if (target.isFile() && sameContent(file, target)) return;
        }
    }

    private static IOException collect(IOException previous, File source, Exception cause) {
        IOException failure = previous != null ? previous : new IOException("cannot copy " + source.getName(), cause);
        if (previous != null) previous.addSuppressed(cause);
        return failure;
    }

    /** 顶层普通文件；存档没有子目录，.cache 等目录和临时文件不算存档。 */
    private static File[] saveFiles(File directory) throws IOException {
        File[] files = directory.listFiles(file -> !Files.isSymbolicLink(file.toPath()) && file.isFile()
                && !lower(file).endsWith(".tmp"));
        if (files == null) throw new IOException("cannot list " + directory);
        Arrays.sort(files);
        return files;
    }

    private static Map<String, File> byLowerName(File directory) throws IOException {
        File[] files = directory.listFiles();
        if (files == null) throw new IOException("cannot list " + directory);
        Map<String, File> result = new HashMap<>();
        for (File file : files) result.put(lower(file), file);
        return result;
    }

    private static String lower(File file) { return file.getName().toLowerCase(Locale.ROOT); }

    private static boolean sameContent(File a, File b) throws IOException {
        return a.length() == b.length()
                && Arrays.equals(Files.readAllBytes(a.toPath()), Files.readAllBytes(b.toPath()));
    }

    /** 先写临时文件并落盘再改名，进程被杀只会留下临时文件，下次由 cleanTemporary 清掉。 */
    private static void copyAtomically(File source, File target) throws IOException {
        Path temporary = new File(target.getParentFile(), "." + target.getName() + TEMP_SUFFIX).toPath();
        try {
            try (InputStream in = Files.newInputStream(source.toPath());
                 FileChannel out = FileChannel.open(temporary, StandardOpenOption.CREATE,
                         StandardOpenOption.TRUNCATE_EXISTING, StandardOpenOption.WRITE)) {
                byte[] bytes = new byte[65536];
                int count;
                while ((count = in.read(bytes)) != -1) {
                    ByteBuffer buffer = ByteBuffer.wrap(bytes, 0, count);
                    while (buffer.hasRemaining()) out.write(buffer);
                }
                out.force(true);
            }
            // 存档页显示的时间取自文件时间；设不上不影响读档。
            temporary.toFile().setLastModified(source.lastModified());
            Files.move(temporary, target.toPath(), StandardCopyOption.ATOMIC_MOVE);
        } finally {
            deleteQuietly(temporary);
        }
    }

    private static void writeMarker(File marker) throws IOException {
        if (!marker.isFile()) Files.write(marker.toPath(), "1\n".getBytes(StandardCharsets.UTF_8));
    }

    private static File retired(File fallback) { return new File(fallback.getPath() + ".merged"); }

    private static File staging(File privateDir) { return new File(privateDir, FALLBACK + ".new"); }

    private static void retire(File fallback) throws IOException {
        File retired = retired(fallback);
        deleteTree(retired);
        Files.move(fallback.toPath(), retired.toPath(), StandardCopyOption.ATOMIC_MOVE);
    }

    private static void cleanTemporary(File saveDir) {
        for (File directory : new File[] {saveDir, new File(saveDir, BACKUP)}) {
            File[] files = directory.listFiles((dir, name) -> name.startsWith(".") && name.endsWith(TEMP_SUFFIX));
            if (files != null) for (File file : files) deleteQuietly(file.toPath());
        }
    }

    private static void deleteQuietly(Path path) {
        try {
            Files.deleteIfExists(path);
        } catch (IOException | SecurityException ignored) {
            // 残留的临时文件不会被当成存档，下次再清。
        }
    }

    /** 仅用于宿主私有目录里的回退副本。 */
    private static void deleteTree(File file) {
        if (!Files.isSymbolicLink(file.toPath())) {
            File[] children = file.listFiles();
            if (children != null) for (File child : children) deleteTree(child);
        }
        deleteQuietly(file.toPath());
    }
}
