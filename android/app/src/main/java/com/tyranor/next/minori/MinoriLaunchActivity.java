package com.tyranor.next.minori;

import android.app.Activity;
import android.app.ActivityManager;
import android.app.AlertDialog;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.os.Environment;
import android.os.Handler;
import android.os.Looper;
import android.provider.Settings;
import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.security.MessageDigest;

/** The only public entry point. Game archives and saves stay in the directory provided by TYN. */
public final class MinoriLaunchActivity extends Activity {
    private boolean requestedPermission;
    @Override public void onCreate(Bundle state) { super.onCreate(state); launch(); }
    @Override public void onResume() { super.onResume(); if (requestedPermission) { requestedPermission=false; launch(); } }
    private void launch() {
        Context ui = this;
        String gameName = "";
        try {
            Bundle extras = getIntent().getExtras();
            if (extras == null) extras = new Bundle();
            Object locale = extras.get(MinoriLaunchRequest.PREFIX + "LOCALE");
            ui = MinoriHostUi.localized(this, locale instanceof String ? (String) locale : "");
            if (!"com.tyranor.next.minori.action.RUN".equals(getIntent().getAction())) {
                throw new IllegalArgumentException(ui.getString(R.string.launch_from_tyn));
            }
            MinoriLaunchRequest request = MinoriLaunchRequest.parse(extras::get, extras::containsKey,
                    message -> android.util.Log.w("TYN-Minori", message));
            gameName = request.gameName;
            if (!request.gameId.isEmpty()) {
                android.util.Log.d("TYN-Minori", "TYN game ID hash=" + Integer.toHexString(request.gameId.hashCode()));
            }
            File root = new File(request.gameDir).getCanonicalFile();
            String path=root.getPath();
            if (!path.startsWith("/storage/") || (path + "/").contains("/Android/data/")
                    || (path + "/").contains("/Android/obb/")) {
                throw new IllegalArgumentException(ui.getString(R.string.shared_storage_required));
            }
            if (!Environment.isExternalStorageManager()) {
                AlertDialog.Builder dialog = new AlertDialog.Builder(ui).setMessage(R.string.storage_permission)
                        .setPositiveButton(R.string.open_settings,(d,w)->{
                    requestedPermission=true;
                    startActivity(new Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, Uri.parse("package:"+getPackageName())));
                }).setNegativeButton(android.R.string.cancel,(d,w)->finish());
                if (!gameName.isEmpty()) dialog.setTitle(gameName);
                dialog.show();
                return;
            }
            if (!root.isDirectory() || !new File(root,"scr.paz").canRead()) {
                throw new IllegalArgumentException(ui.getString(R.string.unreadable_directory));
            }
            // Fail in the launcher's normal error UI rather than crashing NativeActivity.
            System.loadLibrary("c++_shared");
            System.loadLibrary("vlc");
            System.loadLibrary("minori");
            // An absent, empty, or "auto" PROFILE is derived from scr.paz, so an eden game keeps the
            // same GAME_KEY it had when eden was assumed. An explicit profile is only checked for its
            // shape: an unknown game is allowed to try, and the native layer decides what it can read.
            String profile=MinoriProfile.resolve(request.legacyProfile,root);
            byte[] digest=MessageDigest.getInstance("SHA-256").digest((profile+"\0"+path).getBytes(StandardCharsets.UTF_8));
            StringBuilder key=new StringBuilder(); for(int i=0;i<12;i++) key.append(String.format(java.util.Locale.ROOT,"%02x",digest[i]&255));
            if(request.legacyKey!=null && !request.legacyKey.equals(key.toString())) {
                throw new IllegalArgumentException(ui.getString(R.string.key_mismatch));
            }
            File privateDir=new File(getFilesDir(),"games/"+key);
            if(!privateDir.isDirectory() && !privateDir.mkdirs()) throw new IllegalStateException(ui.getString(R.string.save_dir_failed));
            File font=new File(getFilesDir(),"NotoSansSC-Regular-v1.ttf");
            if(!font.isFile()) {
                File temporary=new File(getFilesDir(),"NotoSansSC-Regular.tmp");
                try(java.io.InputStream in=getAssets().open("fonts/NotoSansSC-Regular.ttf");java.io.OutputStream out=new java.io.FileOutputStream(temporary)) {
                    byte[] buffer=new byte[16384];int count;while((count=in.read(buffer))!=-1) out.write(buffer,0,count);
                }
                if(!temporary.renameTo(font)) throw new java.io.IOException(ui.getString(R.string.font_install_failed));
            }
            Intent game=new Intent(this,MinoriActivity.class);
            game.putExtra("gameDir",path); game.putExtra("homeDir",privateDir.getPath());
            game.putExtra("gameProfile",profile);
            game.putExtra("language",request.legacyLanguage);
            game.putExtra("settingsJson",request.settingsJson);
            game.putExtra("hostLocale",request.locale);
            game.putExtra("fontPath",font.getPath());
            startGame(new Launch(ui, gameName, game, root, privateDir, MinoriRunningGame.fingerprint(
                    path, profile, request.legacyLanguage, request.settingsJson)));
        } catch(Exception | LinkageError e) {
            String message = e instanceof MinoriLaunchRequest.InvalidRequest
                    ? ui.getString(MinoriHostUi.message(((MinoriLaunchRequest.InvalidRequest) e).reason))
                    : e.getMessage();
            fail(ui, gameName, message, e);
        }
    }

    private void fail(Context ui, String gameName, String message, Throwable error) {
        android.util.Log.e("TYN-Minori", "启动请求失败", error);
        if (!gameName.isEmpty()) message = gameName + "\n\n" + message;
        new AlertDialog.Builder(ui).setTitle(R.string.launch_failed).setMessage(message)
                .setPositiveButton(R.string.return_to_tyn,(d,w)->finish())
                .setOnCancelListener(d->finish()).show();
    }

    /** A validated request; {@code saveDir} is null when saves fall back to private storage. */
    private static final class Launch {
        final Context ui;
        final String gameName;
        final Intent game;
        final File root, privateDir;
        final String fingerprint;
        File saveDir;
        Launch(Context ui, String gameName, Intent game, File root, File privateDir, String fingerprint) {
            this.ui = ui; this.gameName = gameName; this.game = game;
            this.root = root; this.privateDir = privateDir; this.fingerprint = fingerprint;
        }
    }

    /**
     * The game process reads its parameters only while starting, so a changed request needs a new
     * process. Saves, read history, unlocks and settings are written as they change, and global
     * flags are flushed when the game leaves the foreground.
     */
    private void startGame(Launch launch) {
        Intent game = launch.game;
        MinoriRunningGame.Action action = decide(gamePid(), launch);
        android.util.Log.i("TYN-Minori", "launch action=" + action);
        if (action == MinoriRunningGame.Action.RESUME) {
            // MinoriActivity is singleTask: this only brings its task forward.
            startActivity(game.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            finish();
            return;
        }
        try {
            launch.saveDir = MinoriSaveDir.resolve(launch.root);
        } catch (MinoriSaveDir.EscapeException e) {
            fail(launch.ui, launch.gameName, launch.ui.getString(R.string.save_dir_escape), e);
            return;
        } catch (java.io.IOException | RuntimeException e) {
            android.util.Log.w("TYN-Minori", "游戏目录不可写，存档回退到私有目录", e);
            AlertDialog.Builder dialog = new AlertDialog.Builder(launch.ui).setMessage(R.string.save_dir_fallback)
                    .setPositiveButton(R.string.continue_launch,(d,w)->replaceGame(launch))
                    .setNegativeButton(R.string.return_to_tyn,(d,w)->finish())
                    .setOnCancelListener(d->finish());
            if (!launch.gameName.isEmpty()) dialog.setTitle(launch.gameName);
            dialog.show();
            return;
        }
        replaceGame(launch);
    }

    private MinoriRunningGame.Action decide(int pid, Launch launch) {
        return MinoriRunningGame.decide(pid != 0, read(new File(getFilesDir(), "running-launch")), launch.fingerprint);
    }

    private void replaceGame(Launch launch) {
        File record = new File(getFilesDir(), "running-launch");
        int pid = gamePid();
        try {
            Files.write(record.toPath(), launch.fingerprint.getBytes(StandardCharsets.UTF_8));
        } catch (java.io.IOException e) {
            // The next launch cannot compare and restarts the game, which is the safe direction.
            android.util.Log.w("TYN-Minori", "无法记录本次启动参数", e);
            record.delete();
        }
        // A task left by a dead process would otherwise be recreated with its old extras.
        launch.game.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK);
        if (pid != 0) android.os.Process.killProcess(pid);
        startWhenGone(launch, pid, 100);
    }

    /**
     * Starting before the system has noticed the death could hand the intent to the old process.
     * Saves are only copied once that process can no longer write them.
     */
    private void startWhenGone(Launch launch, int pid, int attempts) {
        if (isFinishing() || isDestroyed()) return;
        if (pid != 0 && gamePid() == pid) {
            if (attempts > 0) {
                new Handler(Looper.getMainLooper()).postDelayed(() -> startWhenGone(launch, pid, attempts - 1), 30);
            } else {
                fail(launch.ui, launch.gameName, launch.ui.getString(R.string.game_still_running), null);
            }
            return;
        }
        try {
            File save = launch.saveDir;
            if (save == null) {
                save = MinoriSaveDir.prepareFallback(launch.privateDir, launch.root);
            } else {
                int copied = MinoriSaveDir.sync(launch.privateDir, save);
                if (copied > 0) android.util.Log.i("TYN-Minori", "saves copied to game directory: " + copied);
            }
            launch.game.putExtra("saveDir", save.getPath());
        } catch (java.io.IOException | RuntimeException e) {
            // Starting with part of the saves would let new files shadow the ones still to be copied.
            fail(launch.ui, launch.gameName, launch.ui.getString(R.string.save_migration_failed), e);
            return;
        }
        startActivity(launch.game);
        finish();
    }

    private int gamePid() {
        java.util.List<ActivityManager.RunningAppProcessInfo> processes =
                ((ActivityManager) getSystemService(ACTIVITY_SERVICE)).getRunningAppProcesses();
        if (processes != null) {
            for (ActivityManager.RunningAppProcessInfo process : processes) {
                if ((getPackageName() + ":game").equals(process.processName)) return process.pid;
            }
        }
        return 0;
    }

    private static String read(File file) {
        try {
            return new String(Files.readAllBytes(file.toPath()), StandardCharsets.UTF_8);
        } catch (java.io.IOException e) {
            return null;
        }
    }
}
