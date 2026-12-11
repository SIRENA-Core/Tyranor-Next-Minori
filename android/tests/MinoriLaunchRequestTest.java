package com.tyranor.next.minori;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

import static com.tyranor.next.minori.MinoriLaunchRequest.LEGACY_PREFIX;
import static com.tyranor.next.minori.MinoriLaunchRequest.PREFIX;

public final class MinoriLaunchRequestTest {
    private static final String DIRECTORY = "/storage/emulated/0/games/sample";

    public static void main(String[] args) {
        Map<String, Object> extras = new HashMap<>(Map.of(
                PREFIX + "PROTOCOL_VERSION", 1,
                PREFIX + "ENGINE", "minori",
                PREFIX + "GAME_ID", "content://example/game",
                PREFIX + "GAME_NAME", "Sample",
                PREFIX + "GAME_DIR", DIRECTORY,
                PREFIX + "SETTINGS_JSON", "{\"gameLanguage\":\"zh-CN\",\"textSpeed\":100}",
                PREFIX + "LOCALE", "ja",
                LEGACY_PREFIX + "GAME_DIR", "/ignored",
                LEGACY_PREFIX + "LANGUAGE", "ja",
                LEGACY_PREFIX + "GAME_KEY", "ignored"));
        extras.put(LEGACY_PREFIX + "PROFILE", "ignored");
        List<String> warnings = new ArrayList<>();
        MinoriLaunchRequest request = parse(extras, warnings);
        equal(DIRECTORY, request.gameDir);
        equal("content://example/game", request.gameId);
        equal("Sample", request.gameName);
        equal("ja", request.locale);
        equal("{\"gameLanguage\":\"zh-CN\",\"textSpeed\":100}", request.settingsJson);
        equal("", request.legacyLanguage);
        equal("", request.legacyProfile);
        equal(null, request.legacyKey);
        equal(0, warnings.size());

        extras.remove(PREFIX + "SETTINGS_JSON");
        equal("", parse(extras, warnings).settingsJson);
        extras.put(PREFIX + "SETTINGS_JSON", 42);
        equal("", parse(extras, warnings).settingsJson);
        equal(1, warnings.size());
        extras.put(PREFIX + "GAME_DIR", 42);
        rejects(extras, MinoriLaunchRequest.Error.MISSING_DIRECTORY);
        extras.put(PREFIX + "GAME_DIR", DIRECTORY);
        extras.put(PREFIX + "ENGINE", "other");
        rejects(extras, MinoriLaunchRequest.Error.WRONG_ENGINE);
        extras.put(PREFIX + "PROTOCOL_VERSION", 2);
        rejects(extras, MinoriLaunchRequest.Error.UPDATE_REQUIRED);
        extras.put(PREFIX + "PROTOCOL_VERSION", "1");
        rejects(extras, MinoriLaunchRequest.Error.INVALID_VERSION);
        extras.remove(PREFIX + "PROTOCOL_VERSION");
        rejects(extras, MinoriLaunchRequest.Error.INVALID_VERSION);

        Map<String, Object> legacy = Map.of(
                LEGACY_PREFIX + "GAME_DIR", DIRECTORY,
                LEGACY_PREFIX + "LANGUAGE", "ja",
                LEGACY_PREFIX + "PROFILE", "auto",
                LEGACY_PREFIX + "GAME_KEY", "legacy-key",
                PREFIX + "FUTURE_FIELD", 1);
        request = parse(legacy, warnings);
        equal(DIRECTORY, request.gameDir);
        equal("ja", request.legacyLanguage);
        equal("auto", request.legacyProfile);
        equal("legacy-key", request.legacyKey);
        equal("{}", request.settingsJson);

        String running = MinoriRunningGame.fingerprint(DIRECTORY, "eden", "", "{\"textSpeed\":1}");
        equal(MinoriRunningGame.Action.START, MinoriRunningGame.decide(false, running, running));
        equal(MinoriRunningGame.Action.RESUME, MinoriRunningGame.decide(true, running, running));
        equal(MinoriRunningGame.Action.RESTART, MinoriRunningGame.decide(true, null, running));
        for (String changed : new String[] {
                MinoriRunningGame.fingerprint(DIRECTORY + "2", "eden", "", "{\"textSpeed\":1}"),
                MinoriRunningGame.fingerprint(DIRECTORY, "other", "", "{\"textSpeed\":1}"),
                MinoriRunningGame.fingerprint(DIRECTORY, "eden", "ja", "{\"textSpeed\":1}"),
                MinoriRunningGame.fingerprint(DIRECTORY, "eden", "", "{\"textSpeed\":2}")}) {
            equal(MinoriRunningGame.Action.RESTART, MinoriRunningGame.decide(true, running, changed));
        }
        System.out.println("MinoriLaunchRequestTest: complete, partial, invalid, legacy and relaunch cases passed");
    }

    private static MinoriLaunchRequest parse(Map<String, Object> extras, List<String> warnings) {
        return MinoriLaunchRequest.parse(extras::get, extras::containsKey, warnings::add);
    }

    private static void rejects(Map<String, Object> extras, MinoriLaunchRequest.Error expected) {
        try {
            parse(extras, new ArrayList<>());
            throw new AssertionError("Expected " + expected);
        } catch (MinoriLaunchRequest.InvalidRequest error) {
            equal(expected, error.reason);
        }
    }

    private static void equal(Object expected, Object actual) {
        if (!java.util.Objects.equals(expected, actual)) {
            throw new AssertionError("Expected " + expected + ", got " + actual);
        }
    }
}
