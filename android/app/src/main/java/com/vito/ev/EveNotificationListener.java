package com.vito.ev;

import android.app.Notification;
import android.content.pm.PackageManager;
import android.os.Bundle;
import android.service.notification.NotificationListenerService;
import android.service.notification.StatusBarNotification;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

public class EveNotificationListener extends NotificationListenerService {
    public static volatile EveNotificationListener instancia;
    public static volatile boolean avisosActivos = true;

    private String ultimoAviso = "";
    private long ultimoAvisoMs = 0;

    @Override
    public void onListenerConnected() {
        instancia = this;
    }

    @Override
    public void onListenerDisconnected() {
        if (instancia == this) instancia = null;
    }

    @Override
    public void onNotificationPosted(StatusBarNotification sbn) {
        if (!avisosActivos) return;
        String texto = describir(sbn);
        if (texto == null) return;

        // Evita repetir el mismo aviso varias veces seguidas
        long ahora = System.currentTimeMillis();
        if (texto.equals(ultimoAviso) && ahora - ultimoAvisoMs < 5000) return;
        ultimoAviso = texto;
        ultimoAvisoMs = ahora;

        EveVoiceService svc = EveVoiceService.instancia;
        if (svc != null) svc.anunciar(texto);
    }

    /** Respuesta a "¿qué notificaciones tengo?" */
    public static String resumenNotificaciones() {
        EveNotificationListener l = instancia;
        if (l == null) {
            return "Necesito acceso a las notificaciones. Actívalo en los ajustes.";
        }
        return l.resumen();
    }

    private String resumen() {
        StatusBarNotification[] activas;
        try {
            activas = getActiveNotifications();
        } catch (Exception e) {
            return "No he podido leer las notificaciones.";
        }

        List<String> lista = new ArrayList<>();
        if (activas != null) {
            // Más recientes primero
            Arrays.sort(activas, (a, b) -> Long.compare(b.getPostTime(), a.getPostTime()));
            for (StatusBarNotification s : activas) {
                String d = describir(s);
                if (d != null) lista.add(d);
            }
        }

        if (lista.isEmpty()) return "No tienes notificaciones nuevas.";

        StringBuilder sb = new StringBuilder();
        sb.append(lista.size() == 1
                ? "Tienes una notificación. "
                : "Tienes " + lista.size() + " notificaciones. ");
        int max = Math.min(3, lista.size());
        for (int i = 0; i < max; i++) sb.append(lista.get(i)).append(". ");
        if (lista.size() > max) sb.append("Y ").append(lista.size() - max).append(" más.");
        return sb.toString().trim();
    }

    /** Devuelve el texto a leer, o null si la notificación no interesa. */
    private String describir(StatusBarNotification sbn) {
        if (getPackageName().equals(sbn.getPackageName())) return null;

        Notification n = sbn.getNotification();
        if (n == null) return null;

        int ruido = Notification.FLAG_ONGOING_EVENT
                | Notification.FLAG_GROUP_SUMMARY
                | Notification.FLAG_FOREGROUND_SERVICE;
        if ((n.flags & ruido) != 0) return null;

        String cat = n.category;
        if (Notification.CATEGORY_PROGRESS.equals(cat)
                || Notification.CATEGORY_TRANSPORT.equals(cat)
                || Notification.CATEGORY_SERVICE.equals(cat)
                || Notification.CATEGORY_SYSTEM.equals(cat)
                || Notification.CATEGORY_STATUS.equals(cat)) {
            return null;
        }

        Bundle e = n.extras;
        CharSequence titulo = e.getCharSequence(Notification.EXTRA_TITLE);
        CharSequence cuerpo = e.getCharSequence(Notification.EXTRA_TEXT);
        if (titulo == null && cuerpo == null) return null;

        String t = titulo != null ? titulo.toString().trim() : "";
        String c = cuerpo != null ? cuerpo.toString().trim() : "";
        if (c.length() > 120) c = c.substring(0, 120);

        String app = nombreApp(sbn.getPackageName());
        return app + ". " + t + (c.isEmpty() ? "" : ": " + c);
    }

    private String nombreApp(String pkg) {
        try {
            PackageManager pm = getPackageManager();
            return pm.getApplicationLabel(pm.getApplicationInfo(pkg, 0)).toString();
        } catch (Exception e) {
            String[] partes = pkg.split("\\.");
            return partes[partes.length - 1];
        }
    }
}