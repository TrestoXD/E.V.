package com.vito.ev;

import android.Manifest;
import android.app.Activity;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.PackageManager;
import android.os.Build;
import android.os.Bundle;
import android.speech.tts.TextToSpeech;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.provider.Settings;

import java.util.Locale;

public class MainActivity extends Activity {
    private TextToSpeech tts;
    private TextView out;

    private final BroadcastReceiver estadoReceiver = new BroadcastReceiver() {
        @Override
        public void onReceive(Context context, Intent intent) {
            String msg = intent.getStringExtra(EveVoiceService.EXTRA_TEXTO);
            if (msg != null && out != null) {
                out.setText(msg);
            }
        }
    };

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);

        requestPermissions(new String[]{
                Manifest.permission.RECORD_AUDIO,
                Manifest.permission.POST_NOTIFICATIONS,
                Manifest.permission.READ_CONTACTS,
                Manifest.permission.CALL_PHONE
        }, 100);

        tts = new TextToSpeech(this, status -> {
            if (status == TextToSpeech.SUCCESS) {
                tts.setLanguage(new Locale("es", "ES"));
            }
        });

        LinearLayout layout = new LinearLayout(this);
        layout.setOrientation(LinearLayout.VERTICAL);
        layout.setPadding(48, 320, 48, 48);

        EditText input = new EditText(this);
        input.setHint("Prueba: pon Daft Punk en Spotify");
        Button btn = new Button(this);
        btn.setText("Enviar a EV (Rust)");
        Button btnVoz = new Button(this);
        btnVoz.setText("Manos libres (2º plano)");
        out = new TextView(this);
        Button btnNotif = new Button(this);
        btnNotif.setText("Dar acceso a notificaciones");
        btnNotif.setOnClickListener(v ->
                startActivity(new Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS)));
        layout.addView(btnNotif);

        btn.setOnClickListener(v -> {
            try {
                String json = RustBridge.procesarTexto(input.getText().toString(), "Vito");
                String respuesta = ActionExecutor.ejecutarDesdeJson(this, json);
                out.setText("JSON: " + json + "\nEV: " + respuesta);
                if (tts != null && respuesta != null) {
                    tts.speak(respuesta, TextToSpeech.QUEUE_FLUSH, null, "ev");
                }
            } catch (Throwable t) {
                out.setText("Error JNI: " + t.getMessage());
            }
        });

        btnVoz.setOnClickListener(v -> {
            if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
                out.setText("Falta el permiso de micrófono: concédelo y vuelve a pulsar.");
                return;
            }
            Intent serviceIntent = new Intent(this, EveVoiceService.class);
            if (EveVoiceService.ejecutando) {
                stopService(serviceIntent);
                out.setText("Servicio de voz detenido.");
            } else {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                    startForegroundService(serviceIntent);
                } else {
                    startService(serviceIntent);
                }
                out.setText("Iniciando servicio en segundo plano...");
            }
        });

        layout.addView(input);
        layout.addView(btn);
        layout.addView(btnVoz);
        layout.addView(out);
        setContentView(layout);
    }

    @Override
    protected void onResume() {
        super.onResume();
        IntentFilter filter = new IntentFilter(EveVoiceService.ACTION_ESTADO);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            registerReceiver(estadoReceiver, filter, Context.RECEIVER_NOT_EXPORTED);
        } else {
            registerReceiver(estadoReceiver, filter);
        }
    }

    @Override
    protected void onPause() {
        unregisterReceiver(estadoReceiver);
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        if (tts != null) tts.shutdown();
        super.onDestroy();
    }
}