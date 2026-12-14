package com.vito.ev;

import android.app.SearchManager;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.provider.ContactsContract;
import android.provider.MediaStore;
import org.json.JSONObject;

public class ActionExecutor {
    public static String ejecutarDesdeJson(Context ctx, String jsonStr) {
        try {
            JSONObject obj = new JSONObject(jsonStr);
            String cmd = obj.optString("cmd", "SPEAK");
            String param = obj.optString("param", "");
            String reply = obj.optString("reply", "");

            switch (cmd) {
                case "SPOTIFY":
                    Intent sp = new Intent(MediaStore.INTENT_ACTION_MEDIA_PLAY_FROM_SEARCH);
                    sp.setPackage("com.spotify.music");
                    sp.putExtra(SearchManager.QUERY, param);
                    sp.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                    ctx.startActivity(sp);
                    break;

                case "CALL":
                    String tel = buscarTelefono(ctx, param);
                    if (tel != null) {
                        Intent call = new Intent(Intent.ACTION_CALL, Uri.parse("tel:" + Uri.encode(tel)));
                        call.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                        ctx.startActivity(call);
                    } else {
                        return "No encontré a " + param + " en tus contactos.";
                    }
                    break;
            }
            return reply;
        } catch (Exception e) {
            return "Error ejecutando acción: " + e.getMessage();
        }
    }

        private static String buscarTelefono(Context ctx, String nombre) {
        String limpio = nombre.trim();
        if (limpio.isEmpty()) return null;

        Uri uri = ContactsContract.CommonDataKinds.Phone.CONTENT_URI;
        String[] proyeccion = new String[]{
                ContactsContract.CommonDataKinds.Phone.DISPLAY_NAME,
                ContactsContract.CommonDataKinds.Phone.NUMBER
        };
        String seleccion = ContactsContract.CommonDataKinds.Phone.DISPLAY_NAME + " LIKE ?";
        String[] args = new String[]{"%" + limpio + "%"};

        try (Cursor c = ctx.getContentResolver().query(uri, proyeccion, seleccion, args, null)) {
            if (c != null && c.moveToFirst()) {
                return c.getString(1);
            }
        } catch (Exception ignored) {}
        return null;
    }

}
