package com.tyranor.next.minori;

import android.app.NativeActivity;
import android.app.AlertDialog;
import android.os.Bundle;
import android.view.WindowManager;

public final class MinoriActivity extends NativeActivity {
    // Read by the native thread after NativeActivity.onCreate starts it.
    public String gameDir, saveDir, language, fontPath, gameProfile;
    private volatile int back;
    private volatile int menu=-2;
    private volatile int commentState=-2;
    public volatile String saveComment="";
    @Override public void onCreate(Bundle state) {
        gameDir=getIntent().getStringExtra("gameDir"); saveDir=getIntent().getStringExtra("saveDir");
        language=getIntent().getStringExtra("language"); if(language==null) language="auto";
        fontPath=getIntent().getStringExtra("fontPath");
        gameProfile=getIntent().getStringExtra("gameProfile"); if(gameProfile==null) gameProfile="auto";
        System.loadLibrary("c++_shared");
        System.loadLibrary("vlc");
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        super.onCreate(state);
    }
    @Override public void onBackPressed() { back=1; }
    @Override public boolean dispatchKeyEvent(android.view.KeyEvent event) {
        if (event.getKeyCode()==android.view.KeyEvent.KEYCODE_BACK || event.getKeyCode()==android.view.KeyEvent.KEYCODE_MENU) {
            if (event.getAction()==android.view.KeyEvent.ACTION_UP) back=1;
            return true;
        }
        return super.dispatchKeyEvent(event);
    }
    public synchronized int consumeBack() {int value=back; back=0; return value;}
    public synchronized int consumeMenu() {int value=menu; menu=-2; return value;}
    public synchronized int consumeCommentState() {int value=commentState; commentState=-2; return value;}
    public void showSaveComment(String initial,int maxChars) { runOnUiThread(()->{
        android.widget.EditText edit=new android.widget.EditText(this);
        edit.setSingleLine(true);edit.setFilters(new android.text.InputFilter[]{new android.text.InputFilter.LengthFilter(maxChars)});
        edit.setText(initial);
        new AlertDialog.Builder(this).setTitle("存档备注").setView(edit)
            .setPositiveButton("保存",(d,w)->{saveComment=edit.getText().toString();commentState=1;})
            .setNegativeButton("取消",(d,w)->commentState=0).setOnCancelListener(d->commentState=0).show();
    });}
    public void showMenu() {runOnUiThread(()->new AlertDialog.Builder(this).setTitle("Minori")
        .setItems(new String[]{"存档","读档","设置","自动播放","快进","返回标题","退出到 TYN","回看记录"},(d,w)->menu=w)
        .setOnCancelListener(d->menu=-1).show());}
    public void showError(String message) {runOnUiThread(()->new AlertDialog.Builder(this).setTitle("Minori 引擎错误")
        .setMessage(message).setPositiveButton("返回 TYN",(d,w)->finish()).setOnCancelListener(d->finish()).show());}
    @Override protected void onDestroy() {super.onDestroy(); android.os.Process.killProcess(android.os.Process.myPid());}
}
