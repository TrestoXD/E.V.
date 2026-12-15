//! Puente JNI: lo que llama la app Android (RustBridge.java).
//! Todo el "cerebro" está en features::asistente; aquí solo hay voz y conversión.

use crate::features::agente::Accion;
use crate::features::asistente;
use jni::JNIEnv;
use jni::objects::{JClass, JShortArray, JString};
use jni::sys::jstring;
use std::sync::{Mutex, OnceLock};
use vosk::{DecodingState, Model, Recognizer};

struct MotorEV {
    rec_wake: Recognizer,
}

static MOTOR: OnceLock<Mutex<MotorEV>> = OnceLock::new();

fn es_wakeword(texto: &str) -> bool {
    texto.to_lowercase().split_whitespace().any(|w| {
        matches!(w, "eve" | "eva" | "ebe" | "ibi" | "hey" | "ev" | "if")
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vito_ev_RustBridge_inicializarMotor<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    models_dir: JString<'local>,
) -> jstring {
    let dir: String = env.get_string(&models_dir).map(|s| s.into()).unwrap_or_default();
    let vosk_path = format!("{}/vosk-es", dir);

    let Some(model) = Model::new(&vosk_path) else {
        return env
            .new_string(format!("No se pudo cargar el modelo Vosk en {}", vosk_path))
            .unwrap()
            .into_raw();
    };

    let wake_words = ["eve", "eva", "ebe", "ibi", "hey", "ev", "if", "[unk]"];
    let Some(rec_wake) = Recognizer::new_with_grammar(&model, 16000.0, &wake_words) else {
        return env
            .new_string("No se pudo crear Recognizer wakeword")
            .unwrap()
            .into_raw();
    };

    let _ = MOTOR.set(Mutex::new(MotorEV { rec_wake }));
    env.new_string("OK").unwrap().into_raw()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vito_ev_RustBridge_procesarAudio<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    samples: JShortArray<'local>,
    _usuario: JString<'local>,
) -> jstring {
    let len = env.get_array_length(&samples).unwrap_or(0) as usize;
    if len == 0 {
        return std::ptr::null_mut();
    }
    let mut pcm = vec![0i16; len];
    if env.get_short_array_region(&samples, 0, &mut pcm).is_err() {
        return std::ptr::null_mut();
    }

    let Some(mutex) = MOTOR.get() else {
        return std::ptr::null_mut();
    };
    let Ok(mut motor) = mutex.lock() else {
        return std::ptr::null_mut();
    };

    let Ok(state) = motor.rec_wake.accept_waveform(&pcm) else {
        return std::ptr::null_mut();
    };

    let texto_actual = match state {
        DecodingState::Running => motor.rec_wake.partial_result().partial.to_string(),
        DecodingState::Finalized => motor
            .rec_wake
            .result()
            .single()
            .map(|r| r.text.to_string())
            .unwrap_or_default(),
        DecodingState::Failed => String::new(),
    };

    let limpio = texto_actual.replace("[unk]", "").trim().to_string();

    if es_wakeword(&limpio) {
        motor.rec_wake.reset();
        let json = serde_json::to_string(&Accion::nueva("WAKE", "", "Dime")).unwrap();
        return env.new_string(json).unwrap().into_raw();
    }

    std::ptr::null_mut()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vito_ev_RustBridge_procesarTexto<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    texto: JString<'local>,
    usuario: JString<'local>,
) -> jstring {
    let prompt: String = env.get_string(&texto).map(|s| s.into()).unwrap_or_default();
    let username: String = env
        .get_string(&usuario)
        .map(|s| s.into())
        .unwrap_or_else(|_| "Vito".into());

    let json = serde_json::to_string(&asistente::responder(&prompt, &username)).unwrap();
    env.new_string(json).unwrap().into_raw()
}
