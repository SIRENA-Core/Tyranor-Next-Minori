package com.tyranor.next.minori;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.os.Environment;
import android.provider.Settings;
import java.io.File;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;

/** The only public entry point. Game archives stay in the directory provided by TYN. */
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
            File save=new File(getFilesDir(),"games/"+key+"/userdata");
            if(!save.isDirectory() && !save.mkdirs()) throw new IllegalStateException(ui.getString(R.string.save_dir_failed));
            File font=new File(getFilesDir(),"NotoSansSC-Regular-v1.ttf");
            if(!font.isFile()) {
                File temporary=new File(getFilesDir(),"NotoSansSC-Regular.tmp");
                try(java.io.InputStream in=getAssets().open("fonts/NotoSansSC-Regular.ttf");java.io.OutputStream out=new java.io.FileOutputStream(temporary)) {
                    byte[] buffer=new byte[16384];int count;while((count=in.read(buffer))!=-1) out.write(buffer,0,count);
                }
                if(!temporary.renameTo(font)) throw new java.io.IOException(ui.getString(R.string.font_install_failed));
            }
            Intent game=new Intent(this,MinoriActivity.class);
            game.putExtra("gameDir",path); game.putExtra("saveDir",save.getPath());
            game.putExtra("gameProfile",profile);
            game.putExtra("language",request.legacyLanguage);
            game.putExtra("settingsJson",request.settingsJson);
            game.putExtra("hostLocale",request.locale);
            game.putExtra("fontPath",font.getPath());
            startActivity(game); finish();
        } catch(Exception | LinkageError e) {
            android.util.Log.e("TYN-Minori", "启动请求失败", e);
            String message = e instanceof MinoriLaunchRequest.InvalidRequest
                    ? ui.getString(MinoriHostUi.message(((MinoriLaunchRequest.InvalidRequest) e).reason))
                    : e.getMessage();
            if (!gameName.isEmpty()) message = gameName + "\n\n" + message;
            new AlertDialog.Builder(ui).setTitle(R.string.launch_failed).setMessage(message)
                    .setPositiveButton(R.string.return_to_tyn,(d,w)->finish())
                    .setOnCancelListener(d->finish()).show();
        }
    }
}
