package com.vito.ev;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.media.AudioFormat;
import android.media.AudioRecord;
import android.media.MediaRecorder;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.speech.RecognitionListener;
import android.speech.RecognizerIntent;
import android.speech.SpeechRecognizer;
import android.speech.tts.TextToSpeech;
import android.speech.tts.UtteranceProgressListener;

import org.json.JSONObject;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Locale;

public class EveVoiceService extends Service {
    public static final String ACTION_STOP = "com.vito.ev.STOP_SERVICE";
    public static final String ACTION_ESTADO = "com.vito.ev.ESTADO_VOZ";
    public static final String EXTRA_TEXTO = "texto";
    public static volatile boolean ejecutando = false;
    public static volatile EveVoiceService instancia;

    private static final String CHANNEL_ID = "ev_voice_channel";
    private static final int NOTIF_ID = 101;

    private volatile boolean hablando = false;
    private volatile long finHabla = 0;
    private volatile boolean dictandoComando = false;

    private TextToSpeech tts;
    private SpeechRecognizer speechRecognizer;
    private PowerManager.WakeLock wakeLock;
    private Handler mainHandler;

    @Override
    public void onCreate() {
        super.onCreate();
        instancia = this;
        mainHandler = new Handler(Looper.getMainLooper());
        crearCanalNotificacion();

        PowerManager pm = (PowerManager) getSystemService(POWER_SERVICE);
        if (pm != null) {
            wakeLock = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "EV::EveVoiceWakeLock");
            wakeLock.acquire();
        }

        tts = new TextToSpeech(this, status -> {
            if (status == TextToSpeech.SUCCESS) {
                tts.setLanguage(new Locale("es", "ES"));
                tts.setOnUtteranceProgressListener(new UtteranceProgressListener() {
                    @Override public void onStart(String id) { hablando = true; }
                    @Override public void onDone(String id) {
                        hablando = false;
                        finHabla = System.currentTimeMillis();
                        if ("wake".equals(id)) {
                            mainHandler.post(() -> iniciarReconocimientoNativo());
                        } else if ("bye".equals(id)) {
                            stopSelf();
                        }
                    }
                    @Override public void onError(String id) {
                        hablando = false;
                        finHabla = System.currentTimeMillis();
                        if ("wake".equals(id)) {
                            mainHandler.post(() -> iniciarReconocimientoNativo());
                        } else if ("bye".equals(id)) {
                            stopSelf();
                        }
                    }
                });
            }
        });

        configurarSpeechRecognizer();
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        if (intent != null && ACTION_STOP.equals(intent.getAction())) {
            stopSelf();
            return START_NOT_STICKY;
        }

        Notification notif = construirNotificacion("Escuchando... di 'Eve'");
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(NOTIF_ID, notif, ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE);
        } else {
            startForeground(NOTIF_ID, notif);
        }

        if (!ejecutando) {
            ejecutando = true;
            iniciarBucleVoz();
        }
        return START_STICKY;
    }

    private void configurarSpeechRecognizer() {
        speechRecognizer = SpeechRecognizer.createSpeechRecognizer(this);
        speechRecognizer.setRecognitionListener(new RecognitionListener() {
            @Override public void onReadyForSpeech(Bundle params) {
                notificarEstado("Escuchando orden...");
            }
            @Override public void onBeginningOfSpeech() {}
            @Override public void onRmsChanged(float rmsdB) {}
            @Override public void onBufferReceived(byte[] buffer) {}
            @Override public void onEndOfSpeech() {}

            @Override
            public void onError(int error) {
                notificarEstado("No te entendí (código " + error + "). Di 'Eve'.");
                dictandoComando = false;
            }

            @Override
            public void onResults(Bundle results) {
                ArrayList<String> matches = results.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION);
                if (matches != null && !matches.isEmpty()) {
                    String frase = matches.get(0);
                    String json = RustBridge.procesarTexto(frase, "Vito");
                    try {
                        JSONObject o = new JSONObject(json);
                        if ("STOP_SERVICE".equals(o.optString("cmd"))) {
                            String resp = o.optString("reply", "Hasta luego");
                            notificarEstado("Servicio detenido por voz.");
                            hablar(resp, "bye");
                            return;
                        }
                    } catch (Exception ignored) {}

                    String resp = ActionExecutor.ejecutarDesdeJson(EveVoiceService.this, json);
                    notificarEstado("Dijiste: " + frase + "\nEV: " + resp);
                    hablar(resp, "ev");
                }
                dictandoComando = false;
            }

            @Override public void onPartialResults(Bundle partialResults) {}
            @Override public void onEvent(int eventType, Bundle params) {}
        });
    }

    private void iniciarReconocimientoNativo() {
        Intent intent = new Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH);
        intent.putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM);
        intent.putExtra(RecognizerIntent.EXTRA_LANGUAGE, "es-ES");
        intent.putExtra(RecognizerIntent.EXTRA_MAX_RESULTS, 1);
        speechRecognizer.startListening(intent);
    }

    private void hablar(String texto, String utteranceId) {
        if (tts != null && texto != null && !texto.isEmpty()) {
            hablando = true;
            tts.speak(texto, TextToSpeech.QUEUE_FLUSH, null, utteranceId);
        }
    }

    private void iniciarBucleVoz() {
        new Thread(() -> {
            AudioRecord rec = null;
            try {
                String dir = getFilesDir().getAbsolutePath();
                String r = RustBridge.inicializarMotor(dir);
                if (!"OK".equals(r)) {
                    notificarEstado(r);
                    stopSelf();
                    return;
                }
                notificarEstado("Escuchando en segundo plano... di 'Eve'");

                int rate = 16000;
                int min = AudioRecord.getMinBufferSize(rate,
                        AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT);
                short[] buf = new short[1600];

                while (ejecutando) {
                    if (dictandoComando) {
                        if (rec != null) {
                            rec.stop();
                            rec.release();
                            rec = null;
                        }
                        Thread.sleep(100);
                        continue;
                    }

                    if (rec == null) {
                        rec = new AudioRecord(MediaRecorder.AudioSource.VOICE_RECOGNITION, rate,
                                AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT,
                                Math.max(min, 16000));
                        rec.startRecording();
                    }

                    int n = rec.read(buf, 0, buf.length, AudioRecord.READ_BLOCKING);
                    if (hablando || System.currentTimeMillis() - finHabla < 400) continue;
                    if (n <= 0) continue;

                    short[] chunk = (n == buf.length) ? buf : Arrays.copyOf(buf, n);
                    String json = RustBridge.procesarAudio(chunk, "Vito");
                    if (json != null) {
                        JSONObject o = new JSONObject(json);
                        if ("WAKE".equals(o.optString("cmd"))) {
                            dictandoComando = true;
                            mainHandler.post(() -> {
                                notificarEstado("¡Te escucho!");
                                hablar("Dime", "wake");
                            });
                        }
                    }
                }
            } catch (Throwable t) {
                notificarEstado("Error voz: " + t.getMessage());
            } finally {
                ejecutando = false;
                if (rec != null) {
                    try { rec.stop(); rec.release(); } catch (Exception ignored) {}
                }
            }
        }).start();
    }

    public void anunciar(String texto) {
        mainHandler.post(() -> {
            if (dictandoComando || tts == null) return;
            hablando = true;
            tts.speak(texto, TextToSpeech.QUEUE_ADD, null, "notif");
        });
    }

    private void notificarEstado(String texto) {
        NotificationManager nm = getSystemService(NotificationManager.class);
        if (nm != null) {
            nm.notify(NOTIF_ID, construirNotificacion(texto));
        }
        Intent i = new Intent(ACTION_ESTADO);
        i.setPackage(getPackageName());
        i.putExtra(EXTRA_TEXTO, texto);
        sendBroadcast(i);
    }

    private void crearCanalNotificacion() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            NotificationChannel channel = new NotificationChannel(
CHANNEL_ID, "Asistente EV", NotificationManager.IMPORTANCE_LOW);
NotificationManager nm = getSystemService(NotificationManager.class);
if (nm != null) nm.createNotificationChannel(channel);
}
}
private Notification construirNotificacion(String texto) {
Intent openIntent = new Intent(this, MainActivity.class);
PendingIntent pi = PendingIntent.getActivity(this, 0, openIntent, PendingIntent.FLAG_IMMUTABLE);
Intent stopIntent = new Intent(this, EveVoiceService.class);
stopIntent.setAction(ACTION_STOP);
PendingIntent stopPi = PendingIntent.getService(
this, 1, stopIntent, PendingIntent.FLAG_IMMUTABLE);
Notification.Builder builder = (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O)
? new Notification.Builder(this, CHANNEL_ID)
: new Notification.Builder(this);
return builder.setContentTitle("EV Asistente Activo")
.setContentText(texto)
.setSmallIcon(android.R.drawable.ic_btn_speak_now)
.setContentIntent(pi)
.addAction(android.R.drawable.ic_menu_close_clear_cancel, "Desactivar", stopPi)
.setOngoing(true)
.build();
}
@Override
public void onDestroy() {
        instancia = null;
ejecutando = false;
if (wakeLock != null && wakeLock.isHeld()) wakeLock.release();
if (speechRecognizer != null) speechRecognizer.destroy();
if (tts != null) tts.shutdown();
super.onDestroy();
}
@Override
public IBinder onBind(Intent intent) {
return null;
}
}