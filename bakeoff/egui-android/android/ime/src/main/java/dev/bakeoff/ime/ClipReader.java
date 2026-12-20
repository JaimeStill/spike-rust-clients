package dev.bakeoff.ime;

import android.content.BroadcastReceiver;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.util.Log;

/**
 * Logs what the clipboard holds, with its line breaks and backslashes escaped. Only the input method that is
 * set as the default may read the clipboard from the background, so this sits in its package.
 */
public class ClipReader extends BroadcastReceiver {
    @Override
    public void onReceive(Context context, Intent intent) {
        ClipData clip = context.getSystemService(ClipboardManager.class).getPrimaryClip();
        CharSequence text = clip == null || clip.getItemCount() == 0 ? null : clip.getItemAt(0).getText();
        String said = text == null ? "<none>" : text.toString().replace("\\", "\\\\").replace("\n", "\\n");
        Log.i("ClipReader", "clip '" + said + "'");
    }
}
