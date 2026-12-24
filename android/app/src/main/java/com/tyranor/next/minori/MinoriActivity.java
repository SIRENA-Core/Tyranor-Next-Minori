package com.tyranor.next.minori;

import android.app.NativeActivity;
import android.app.AlertDialog;
import android.content.Context;
import android.os.Bundle;
import android.view.WindowManager;

public final class MinoriActivity extends NativeActivity {
    // Read by the native thread after NativeActivity.onCreate starts it.
    public String gameDir, saveDir, homeDir, language, fontPath, gameProfile, settingsJson;
    private Context hostUi;
    private volatile int back;
    private volatile int menu=-2;
    private volatile int commentState=-2;
    public volatile String saveComment="";
    @Override public void onCreate(Bundle state) {
        gameDir=getIntent().getStringExtra("gameDir"); saveDir=getIntent().getStringExtra("saveDir");
        // 旧版留下的任务记录没有这一项。
        homeDir=getIntent().getStringExtra("homeDir"); if(homeDir==null) homeDir=saveDir;
        language=getIntent().getStringExtra("language"); if(language==null) language="auto";
        fontPath=getIntent().getStringExtra("fontPath");
        gameProfile=getIntent().getStringExtra("gameProfile"); if(gameProfile==null) gameProfile="auto";
        settingsJson=getIntent().getStringExtra("settingsJson"); if(settingsJson==null) settingsJson="{}";
        hostUi=MinoriHostUi.localized(this, getIntent().getStringExtra("hostLocale"));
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
    public void showSaveComment(String initial,int maxChars,boolean chinese) { runOnUiThread(()->{
        android.widget.EditText edit=new android.widget.EditText(this);
        edit.setSingleLine(true);edit.setFilters(new android.text.InputFilter[]{new android.text.InputFilter.LengthFilter(maxChars)});
        edit.setText(initial);
        new AlertDialog.Builder(this).setTitle(chinese?"存档备注":"セーブコメント").setView(edit)
            .setPositiveButton(chinese?"保存":"保存する",(d,w)->{saveComment=edit.getText().toString();commentState=1;})
            .setNegativeButton(chinese?"取消":"キャンセル",(d,w)->commentState=0).setOnCancelListener(d->commentState=0).show();
    });}
    // 条目下标与原生侧一一对应，只能在末尾追加；8 是底部常驻的快捷栏开关。
    public void showMenu(boolean chinese,boolean quickbar) {
        String[] items=chinese
            ? new String[]{"存档","读档","设置","自动播放","快进","返回标题","退出到 TYN","回看记录"}
            : new String[]{"セーブ","ロード","設定","オートモード","スキップ","タイトルに戻る","TYN に戻る","バックログ"};
        String toggle=chinese
            ? (quickbar?"隐藏快捷栏":"显示快捷栏")
            : (quickbar?"クイックバーを隠す":"クイックバーを表示");
        runOnUiThread(()->new AlertDialog.Builder(this).setTitle("Minori")
            .setItems(items,(d,w)->menu=w)
            .setNeutralButton(toggle,(d,w)->menu=8)
            .setOnCancelListener(d->menu=-1).show());
    }
    public void showError(String message) {runOnUiThread(()->new AlertDialog.Builder(hostUi).setTitle(R.string.engine_error)
        .setMessage(message).setPositiveButton(R.string.return_to_tyn,(d,w)->finish()).setOnCancelListener(d->finish()).show());}
    @Override protected void onDestroy() {super.onDestroy(); android.os.Process.killProcess(android.os.Process.myPid());}
}
