package com.vito.ev;

import android.Manifest;
import android.app.Activity;
import android.os.Bundle;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;

public class MainActivity extends Activity {
    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);

        requestPermissions(new String[]{
                Manifest.permission.RECORD_AUDIO,
                Manifest.permission.POST_NOTIFICATIONS,
                Manifest.permission.READ_CONTACTS,
                Manifest.permission.CALL_PHONE
        }, 100);

        LinearLayout layout = new LinearLayout(this);
        layout.setOrientation(LinearLayout.VERTICAL);
        layout.setPadding(48, 320, 48, 48); // Margen superior amplio para que no lo tape la barra

        EditText input = new EditText(this);
        input.setHint("Prueba: pon Daft Punk en Spotify");
        Button btn = new Button(this);
        btn.setText("Enviar a EV (Rust)");
        TextView out = new TextView(this);

        btn.setOnClickListener(v -> {
            try {
                String json = RustBridge.procesarTexto(input.getText().toString(), "Vito");
                String respuesta = ActionExecutor.ejecutarDesdeJson(this, json);
                out.setText("JSON: " + json + "\nEV: " + respuesta);
            } catch (Throwable t) {
                out.setText("Error JNI: " + t.getMessage());
            }
        });

        layout.addView(input);
        layout.addView(btn);
        layout.addView(out);
        setContentView(layout);
    }
}
