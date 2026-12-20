package dev.bakeoff.ime;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.graphics.Color;
import android.inputmethodservice.InputMethodService;
import android.util.Log;
import android.view.Gravity;
import android.view.View;
import android.view.inputmethod.InputConnection;
import android.widget.TextView;

/**
 * An input method driven by broadcasts. It makes the calls a real one makes, on the same
 * InputConnection, so each step of composing can be checked.
 */
public class TestIme extends InputMethodService {
    private final BroadcastReceiver receiver = new BroadcastReceiver() {
        @Override
        public void onReceive(Context context, Intent intent) {
            InputConnection field = getCurrentInputConnection();
            String op = String.valueOf(intent.getStringExtra("op"));
            String text = intent.getStringExtra("text");
            int a = intent.getIntExtra("a", 0);
            int b = intent.getIntExtra("b", 0);
            if (field == null) {
                Log.i("TestIme", op + ": no input connection");
                return;
            }
            switch (op) {
                case "compose": field.setComposingText(text, 1); break;
                case "commit": field.commitText(text, 1); break;
                case "region": field.setComposingRegion(a, b); break;
                case "finish": field.finishComposingText(); break;
                case "delete": field.deleteSurroundingText(a, b); break;
                case "select": field.setSelection(a, b); break;
                case "read": break;
                default: Log.i("TestIme", "unknown " + op);
            }
            Log.i("TestIme", op + " '" + text + "' " + a + " " + b + ", before the cursor: '"
                    + field.getTextBeforeCursor(1000, 0) + "', after: '"
                    + field.getTextAfterCursor(1000, 0) + "'");
        }
    };

    @Override
    public void onCreate() {
        super.onCreate();
        registerReceiver(receiver, new IntentFilter("dev.bakeoff.ime.DO"), RECEIVER_EXPORTED);
    }

    @Override
    public void onDestroy() {
        unregisterReceiver(receiver);
        super.onDestroy();
    }

    @Override
    public View onCreateInputView() {
        TextView view = new TextView(this);
        view.setText("Test input method");
        view.setGravity(Gravity.CENTER);
        view.setBackgroundColor(Color.rgb(90, 40, 110));
        view.setTextColor(Color.WHITE);
        view.setMinHeight((int) (280 * getResources().getDisplayMetrics().density));
        return view;
    }
}
