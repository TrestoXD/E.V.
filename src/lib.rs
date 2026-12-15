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

struct MotorEV {
    rec_wake: Recognizer,
}

static MOTOR: OnceLock<Mutex<MotorEV>> = OnceLock::new();

fn es_wakeword(texto: &str) -> bool {
    texto.to_lowercase().split_whitespace().any(|w| {
        matches!(w, "eve" | "eva" | "ebe" | "ibi" | "hey" | "ev" | "if")
    })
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

    let url = format!("https://api.duckduckgo.com/?q={}&format=json&no_html=1&skip_disambig=1", encoded);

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

fn normalizar(t: &str) -> String {
    t.to_lowercase()
        .replace('á', "a").replace('é', "e").replace('í', "i")
        .replace('ó', "o").replace('ú', "u")
}

fn es_comando_apagar(texto: &str) -> bool {
    let t = normalizar(texto);
    ["pagate", "desactivate", "des activate", "cierrate",
        "detente", "deja de escuchar", "para de escuchar"]
        .iter()
        .any(|f| t.contains(f))
}

fn ejecutar_intencion(prompt: &str, username: &str) -> AccionAndroid {
    let limpio = prompt
        .replace(['¿', '?', '¡', '!', '.', ','], "")
        .trim()
        .to_string();

    if es_comando_apagar(&limpio) {
        return AccionAndroid {
            cmd: "STOP_SERVICE".into(),
            param: "".into(),
            reply: "Desactivándome, hasta luego.".into(),
        };
    }

    let n = normalizar(&limpio);
    let habla_de_avisos = n.contains("avis")
        || (n.contains("notificacion")
        && (n.contains("activa") || n.contains("silencia") || n.contains("quita")));
    if habla_de_avisos {
        let off = ["desactiva", "quita", "silencia", "no me", "no avises"]
            .iter().any(|f| n.contains(f));
        return AccionAndroid {
            cmd: if off { "AVISOS_OFF" } else { "AVISOS_ON" }.into(),
            param: "".into(),
            reply: if off { "Avisos desactivados." } else { "Avisos activados." }.into(),
        };
    }

    match features::interpreter::get_function(&limpio, username) {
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
        features::interpreter::TipoRespuesta::Bateria => AccionAndroid {
            cmd: "BATTERY".into(),
            param: "".into(),
            reply: "".into(),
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
