pub mod features;

use jni::JNIEnv;
use jni::objects::{JClass, JString};
use jni::sys::jstring;
use serde::Serialize;

#[derive(Serialize)]
struct AccionAndroid {
    cmd: String,
    param: String,
    reply: String,
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vito_ev_RustBridge_procesarTexto<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    texto: JString<'local>,
    usuario: JString<'local>,
) -> jstring {
    let prompt: String = env
        .get_string(&texto)
        .map(|s| s.into())
        .unwrap_or_default();
    let username: String = env
        .get_string(&usuario)
        .map(|s| s.into())
        .unwrap_or_else(|_| "Usuario".into());

    let accion = match features::interpreter::get_function(&prompt, &username) {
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
            reply: format!("Hoy es {}", chrono::Local::now().format("%d/%m/%Y")),
        },
        features::interpreter::TipoRespuesta::LeerNotificaciones => AccionAndroid {
            cmd: "READ_NOTIFS".into(),
            param: "".into(),
            reply: "Revisando tus notificaciones".into(),
        },
        features::interpreter::TipoRespuesta::Buscar(q)
        | features::interpreter::TipoRespuesta::Persona(q) => AccionAndroid {
            cmd: "SEARCH".into(),
            param: q.clone(),
            reply: format!("Buscando {}", q),
        },
        features::interpreter::TipoRespuesta::Hablar(msg) => AccionAndroid {
            cmd: "SPEAK".into(),
            param: "".into(),
            reply: msg,
        },
    };

    let json = serde_json::to_string(&accion)
        .unwrap_or_else(|_| r#"{"cmd":"SPEAK","param":"","reply":"Error interno"}"#.into());

    env.new_string(json)
        .expect("No se pudo crear JString")
        .into_raw()
}
