package com.tyranor.next.minori;

import java.io.File;
import java.io.RandomAccessFile;
import java.security.MessageDigest;
import java.util.Arrays;
import java.util.Locale;

/**
 * Resolves the TYN {@code PROFILE} extra into the profile string used for the
 * {@code GAME_KEY} and handed to the native layer.
 *
 * <p>An explicit profile other than {@code auto} is only checked against the
 * naming rule and then kept verbatim: an unknown game is allowed to try, and a
 * supported game is never rejected here. A missing, empty, or {@code auto}
 * profile is derived from the first 36 bytes of {@code scr.paz} so that a game
 * whose archives already work needs no explicit profile.
 *
 * <p>Deriving is stable by construction: the same game directory always yields
 * the same profile, so the derived {@code GAME_KEY} does not move between runs.
 * Old v0 archives whose header cannot be read this way fall back to a hash of the
 * raw header and are re-parsed by the native layer.
 */
public final class MinoriProfile {
    public static final String EDEN = "eden";
    public static final String PERSEUS = "perseus";
    public static final String AUTO = "auto";
    /** Prefix of the stable fallback profile, followed by 12 hex characters. */
    public static final String FALLBACK_PREFIX = "paz-";
    private static final int HEADER_LEN = 36;
    private static final int PREFIX_LEN = 32;
    private static final int FALLBACK_BYTES = 6;

    private MinoriProfile() {}

    /**
     * Returns the profile to use: the validated explicit value, or a value derived
     * from {@code scr.paz} inside {@code gameDir}.
     *
     * @param supplied the raw {@code PROFILE} extra, may be {@code null}
     * @param gameDir  the canonical game directory that holds {@code scr.paz}
     * @throws IllegalArgumentException when an explicit profile breaks the naming rule
     */
    public static String resolve(String supplied, File gameDir) {
        String explicit = explicitProfile(supplied);
        if (explicit != null) {
            return explicit;
        }
        byte[] header = readHeader(gameDir);
        return derive(header);
    }

    /**
     * Returns the explicit profile, or {@code null} when {@code PROFILE} is absent,
     * empty, or {@code auto} and therefore has to be derived.
     */
    public static String explicitProfile(String supplied) {
        if (supplied == null) {
            return null;
        }
        if (supplied.isEmpty() || AUTO.equalsIgnoreCase(supplied)) {
            return null;
        }
        if (!isProfileName(supplied)) {
            throw new IllegalArgumentException(
                "PROFILE 不合法，仅允许小写字母、数字、_、-，首字符须为字母或数字，最长 64 字符：" + supplied);
        }
        return supplied;
    }

    /** {@code [a-z0-9][a-z0-9_-]{0,63}} without a regular expression. */
    public static boolean isProfileName(String value) {
        if (value == null || value.isEmpty() || value.length() > 64) {
            return false;
        }
        if (!isProfileStart(value.charAt(0))) {
            return false;
        }
        for (int i = 1; i < value.length(); i++) {
            if (!isProfileChar(value.charAt(i))) {
                return false;
            }
        }
        return true;
    }

    /**
     * Derives a profile from raw {@code scr.paz} header bytes (the first 36 bytes).
     * Missing bytes are treated as zero, so a truncated or unreadable header still
     * produces a stable fallback instead of an exception.
     */
    public static String derive(byte[] rawHeader) {
        byte[] header = Arrays.copyOf(rawHeader == null ? new byte[0] : rawHeader, HEADER_LEN);
        int xor = header[35] & 255;
        byte[] prefix = new byte[PREFIX_LEN];
        for (int i = 0; i < PREFIX_LEN; i++) {
            prefix[i] = (byte) (header[i] ^ xor);
        }
        int length = 0;
        while (length < PREFIX_LEN && prefix[length] != 0) {
            length++;
        }
        String text = printable(prefix, length);
        String name = text != null ? normalize(text) : null;
        return name != null ? name : fallback(Arrays.copyOf(header, PREFIX_LEN));
    }

    /** Stable {@code paz-xxxxxxxxxxxx} profile from the raw 32 header bytes. */
    public static String fallback(byte[] rawPrefix) {
        byte[] digest;
        try {
            digest = MessageDigest.getInstance("SHA-256").digest(rawPrefix);
        } catch (Exception error) {
            throw new IllegalStateException("SHA-256 unavailable", error);
        }
        StringBuilder name = new StringBuilder(FALLBACK_PREFIX);
        for (int i = 0; i < FALLBACK_BYTES; i++) {
            name.append(String.format(Locale.ROOT, "%02x", digest[i] & 255));
        }
        return name.toString();
    }

    private static byte[] readHeader(File gameDir) {
        byte[] header = new byte[HEADER_LEN];
        try (RandomAccessFile file = new RandomAccessFile(new File(gameDir, "scr.paz"), "r")) {
            file.readFully(header);
        } catch (java.io.IOException error) {
            throw new IllegalArgumentException("无法读取 scr.paz 头部：" + error.getMessage(), error);
        }
        return header;
    }

    /** The NUL-terminated prefix, or {@code null} when it is empty or not printable ASCII. */
    private static String printable(byte[] bytes, int length) {
        if (length == 0) {
            return null;
        }
        char[] chars = new char[length];
        for (int i = 0; i < length; i++) {
            int value = bytes[i] & 255;
            if (value < 0x20 || value > 0x7e) {
                return null;
            }
            chars[i] = (char) value;
        }
        return new String(chars);
    }

    /** Known titles collapse to one profile; any other prefix is kept, never whitelisted. */
    private static String normalize(String text) {
        String lower = text.toLowerCase(Locale.ROOT);
        if (lower.equals("eden_main") || lower.equals("eden_plusmosaic")) {
            return EDEN;
        }
        if (lower.equals(PERSEUS)) {
            return PERSEUS;
        }
        StringBuilder filtered = new StringBuilder(lower.length());
        for (int i = 0; i < lower.length(); i++) {
            char c = lower.charAt(i);
            if (isProfileChar(c)) {
                filtered.append(c);
            }
        }
        int start = 0;
        while (start < filtered.length() && !isProfileStart(filtered.charAt(start))) {
            start++;
        }
        String name = filtered.substring(start);
        if (name.isEmpty()) {
            return null;
        }
        return isProfileName(name) ? name : null;
    }

    private static boolean isProfileStart(char c) {
        return (c >= 'a' && c <= 'z') || (c >= '0' && c <= '9');
    }

    private static boolean isProfileChar(char c) {
        return isProfileStart(c) || c == '_' || c == '-';
    }
}
