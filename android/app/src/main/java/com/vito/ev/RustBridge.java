package com.vito.ev;

public class RustBridge {
    static {
        System.loadLibrary("vosk");
        System.loadLibrary("ev_core");
    }

    public static native String inicializarMotor(String modelsDir);
    public static native String procesarAudio(short[] samples, String usuario);
    public static native String procesarTexto(String texto, String usuario);
}
