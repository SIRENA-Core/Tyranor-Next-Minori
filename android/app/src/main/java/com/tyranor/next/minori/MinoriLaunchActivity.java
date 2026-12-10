package com.tyranor.next.minori;

import android.app.Activity;
import android.app.AlertDialog;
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
    public static final String PREFIX = "com.tyranor.next.minori.extra.";
    private boolean requestedPermission;
    @Override public void onCreate(Bundle state) { super.onCreate(state); launch(); }
    @Override public void onResume() { super.onResume(); if (requestedPermission) { requestedPermission=false; launch(); } }
    private void launch() {
        try {
            if (!("com.tyranor.next.minori.action.RUN").equals(getIntent().getAction())) throw new IllegalArgumentException("请从 Tyranor Next 启动游戏。");
            String supplied = getIntent().getStringExtra(PREFIX + "GAME_DIR");
            if (supplied == null || supplied.isEmpty()) throw new IllegalArgumentException("缺少游戏目录 GAME_DIR。");
            File root = new File(supplied).getCanonicalFile();
            String path=root.getPath();
            if (!path.startsWith("/storage/") || path.contains("/Android/data/") || path.contains("/Android/obb/")) throw new IllegalArgumentException("游戏目录必须位于可共享存储中。");
            if (!Environment.isExternalStorageManager()) {
                new AlertDialog.Builder(this).setMessage("Minori 需要读取游戏目录。请允许“所有文件访问权限”，随后返回。").setPositiveButton("去设置",(d,w)->{
                    requestedPermission=true;
                    startActivity(new Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, Uri.parse("package:"+getPackageName())));
                }).setNegativeButton("取消",(d,w)->finish()).show(); return;
            }
            if (!root.isDirectory() || !new File(root,"scr.paz").canRead()) throw new IllegalArgumentException("无法读取游戏目录或缺少 scr.paz。");
            // Fail in the launcher's normal error UI rather than crashing NativeActivity.
            System.loadLibrary("c++_shared");
            System.loadLibrary("vlc");
            System.loadLibrary("minori");
            // An absent, empty, or "auto" PROFILE is derived from scr.paz, so an eden game keeps the
            // same GAME_KEY it had when eden was assumed. An explicit profile is only checked for its
            // shape: an unknown game is allowed to try, and the native layer decides what it can read.
            String profile=MinoriProfile.resolve(getIntent().getStringExtra(PREFIX+"PROFILE"),root);
            byte[] digest=MessageDigest.getInstance("SHA-256").digest((profile+"\0"+path).getBytes(StandardCharsets.UTF_8));
            StringBuilder key=new StringBuilder(); for(int i=0;i<12;i++) key.append(String.format(java.util.Locale.ROOT,"%02x",digest[i]&255));
            String suppliedKey=getIntent().getStringExtra(PREFIX+"GAME_KEY");
            if(suppliedKey!=null && !suppliedKey.equals(key.toString())) throw new IllegalArgumentException("GAME_KEY 与游戏目录不匹配。");
            File save=new File(getFilesDir(),"games/"+key+"/userdata");
            if(!save.isDirectory() && !save.mkdirs()) throw new IllegalStateException("无法创建存档目录。");
            File font=new File(getFilesDir(),"NotoSansSC-Regular-v1.ttf");
            if(!font.isFile()) {
                File temporary=new File(getFilesDir(),"NotoSansSC-Regular.tmp");
                try(java.io.InputStream in=getAssets().open("fonts/NotoSansSC-Regular.ttf");java.io.OutputStream out=new java.io.FileOutputStream(temporary)) {
                    byte[] buffer=new byte[16384];int count;while((count=in.read(buffer))!=-1) out.write(buffer,0,count);
                }
                if(!temporary.renameTo(font)) throw new java.io.IOException("无法安装内置字体。");
            }
            Intent game=new Intent(this,MinoriActivity.class);
            game.putExtra("gameDir",path); game.putExtra("saveDir",save.getPath());
            game.putExtra("gameProfile",profile);
            game.putExtra("language",getIntent().getStringExtra(PREFIX+"LANGUAGE"));
            game.putExtra("fontPath",font.getPath());
            startActivity(game); finish();
        } catch(Exception | LinkageError e) {
            android.util.Log.e("TYN-Minori", "启动请求失败", e);
            new AlertDialog.Builder(this).setTitle("Minori 启动失败").setMessage(e.getMessage()).setPositiveButton("返回",(d,w)->finish()).setOnCancelListener(d->finish()).show();
        }
    }
}
