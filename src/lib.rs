pub mod features;

use jni::JNIEnv;
use jni::objects::{JClass, JShortArray, JString};
use jni::sys::jstring;
use serde::Serialize;
use std::sync::{Mutex, OnceLock};
use vosk::{DecodingState, Model, Recognizer};

#[derive(Serialize)]
struct AccionAndroid {
    cmd: String,
    param: String,
    reply: String,
}

enum EstadoVoz {
    Idle,
    Listening,
}

struct MotorEV {
    rec: Recognizer,
    estado: EstadoVoz,
    frames_escuchando: usize,
}

static MOTOR: OnceLock<Mutex<MotorEV>> = OnceLock::new();

fn es_wakeword(texto: &str) -> bool {
    let t = texto.to_lowercase();
    t.contains("eve") || t.contains("ibi") || t.contains("ev") || t.contains("hey")
}

fn buscar_duckduckgo(query: &str) -> String {
    let encoded: String = query
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            b' ' => "+".to_string(),
            _ => format!("%{:02X}", b),
        })
        .collect();

    let url = format!(
        "https://duckduckgo.com{}&format=json&no_html=1&skip_disambig=1",
        encoded
    );

    if let Ok(mut resp) = ureq::get(&url).header("User-Agent", "EV-Assistant/1.0").call() {
        if let Ok(json) = resp.body_mut().read_json::<serde_json::Value>() {
            if let Some(ans) = json["Answer"].as_str().filter(|s| !s.trim().is_empty()) {
                return ans.to_string();
            }
            if let Some(abs) = json["AbstractText"].as_str().filter(|s| !s.trim().is_empty()) {
                return abs.split('.').next().unwrap_or(abs).to_string();
            }
        }
    }
    "No encontré una respuesta rápida para eso.".into()
}

fn ejecutar_intencion(prompt: &str, username: &str) -> AccionAndroid {
    match features::interpreter::get_function(prompt, username) {
        features::interpreter::TipoRespuesta::Spotify(q) => AccionAndroid {
            cmd: "SPOTIFY".into(),
            param: q.clone(),
            reply: format!("Poniendo {} en Spotify", q),
        },
        features::interpreter::TipoRespuesta::Llamar(c) => AccionAndroid {
            cmd: "CALL".into(),
            param: c.clone(),
            reply: format!("Llamando a {}", c),
        },
        features::interpreter::TipoRespuesta::Hora => AccionAndroid {
            cmd: "SPEAK".into(),
            param: "".into(),
            reply: format!("Son las {}", chrono::Local::now().format("%H:%M")),
        },
        features::interpreter::TipoRespuesta::Fecha => AccionAndroid {
            cmd: "SPEAK".into(),
            param: "".into(),
            reply: format!("Hoy es {}", chrono::Local::now().format("%d del %m")),
        },
        features::interpreter::TipoRespuesta::LeerNotificaciones => AccionAndroid {
            cmd: "READ_NOTIFS".into(),
            param: "".into(),
            reply: "Revisando tus notificaciones".into(),
        },
        features::interpreter::TipoRespuesta::Buscar(q)
        | features::interpreter::TipoRespuesta::Persona(q) => AccionAndroid {
            cmd: "SPEAK".into(),
            param: q.clone(),
            reply: buscar_duckduckgo(&q),
        },
        features::interpreter::TipoRespuesta::Hablar(msg) => AccionAndroid {
            cmd: "SPEAK".into(),
            param: "".into(),
            reply: msg,
        },
    }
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

    let Some(rec) = Recognizer::new(&model, 16000.0) else {
        return env
            .new_string("No se pudo crear Recognizer de Vosk")
            .unwrap()
            .into_raw();
    };

    let _ = MOTOR.set(Mutex::new(MotorEV {
        rec,
        estado: EstadoVoz::Idle,
        frames_escuchando: 0,
    }));

    env.new_string("OK").unwrap().into_raw()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vito_ev_RustBridge_procesarAudio<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    samples: JShortArray<'local>,
    usuario: JString<'local>,
) -> jstring {
    let username: String = env
        .get_string(&usuario)
        .map(|s| s.into())
        .unwrap_or_else(|_| "Vito".into());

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

        let Ok(state) = motor.rec.accept_waveform(&pcm) else {
        return std::ptr::null_mut();
    };

    match motor.estado {
        EstadoVoz::Idle => {
            let texto_actual = match state {
                DecodingState::Running => motor.rec.partial_result().partial.to_string(),
                DecodingState::Finalized => motor
                    .rec
                    .result()
                    .single()
                    .map(|r| r.text.to_string())
                    .unwrap_or_default(),
                DecodingState::Failed => String::new(),
            };

            if es_wakeword(&texto_actual) {
                motor.rec.reset();
                motor.estado = EstadoVoz::Listening;
                motor.frames_escuchando = 0;

                let json = serde_json::to_string(&AccionAndroid {
                    cmd: "WAKE".into(),
                    param: "".into(),
                    reply: "Dime".into(),
                })
                .unwrap();
                return env.new_string(json).unwrap().into_raw();
            }
            std::ptr::null_mut()
        }
        EstadoVoz::Listening => {
            motor.frames_escuchando += 1;

            if matches!(state, DecodingState::Finalized) || motor.frames_escuchando > 90 {
                let texto_final = motor
                    .rec
                    .result()
                    .single()
                    .map(|r| r.text.trim().to_string())
                    .unwrap_or_default();

                motor.rec.reset();
                motor.estado = EstadoVoz::Idle;
                motor.frames_escuchando = 0;

                if texto_final.is_empty() {
                    return std::ptr::null_mut();
                }

                let json = serde_json::to_string(&ejecutar_intencion(&texto_final, &username)).unwrap();
                return env.new_string(json).unwrap().into_raw();
            }
            std::ptr::null_mut()
        }
    }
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

    let json = serde_json::to_string(&ejecutar_intencion(&prompt, &username)).unwrap();
    env.new_string(json).unwrap().into_raw()
}
