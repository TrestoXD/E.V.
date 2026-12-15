//! Batería de frases para comprobar la comprensión de EV.
//! La usan el terminal (`ev --probar` o `:probar`) y `cargo test`.
//! Cuando EV falle con una frase real, añádela aquí con lo que debería hacer.

use crate::features::agente::{procesar, Accion};

/// (frase, comando esperado, valor esperado)
///   SPEAK                -> la respuesta empieza por ese texto ("@hora" = una hora)
///   SPOTIFY/CALL/SEARCH  -> el parámetro es exactamente ese
///   cualquier otro       -> solo se mira el comando
pub const CASOS: &[(&str, &str, &str)] = &[
    // música
    ("pon Daft Punk en Spotify", "SPOTIFY", "daft punk"),
    ("en Spotify pon Daft Punk", "SPOTIFY", "daft punk"),
    ("ponme algo de Queen", "SPOTIFY", "queen"),
    ("oye eve, ¿podrías ponerme la canción Bohemian Rhapsody?", "SPOTIFY", "bohemian rhapsody"),
    ("quiero que pongas música de los 80", "SPOTIFY", "los 80"),
    ("reproduce Thunderstruck", "SPOTIFY", "thunderstruck"),
    ("quiero escuchar a Shakira", "SPOTIFY", "shakira"),
    ("por favor ponme un poco de rock", "SPOTIFY", "rock"),
    ("ponme por favor algo de Metallica en Spotify", "SPOTIFY", "metallica"),
    ("pon música en youtube", "SPEAK", "De momento solo sé"),
    ("pon", "SPEAK", "¿Qué quieres escuchar"),
    ("pon una alarma a las 7", "SPEAK", "No te he entendido"),
    // llamadas
    ("llama a mamá", "CALL", "mamá"),
    ("llama a mi hermano", "CALL", "hermano"),
    ("quiero que llames a Juan", "CALL", "juan"),
    ("puedes llamar a Ana por favor", "CALL", "ana"),
    ("llámame a casa", "CALL", "casa"),
    // búsquedas y conocimiento
    ("busca información sobre el Real Madrid", "SEARCH", "real madrid"),
    ("búscame recetas de paella", "SEARCH", "recetas de paella"),
    ("quién es Messi", "SEARCH", "messi"),
    ("quién fue Cervantes", "SEARCH", "cervantes"),
    ("qué es la fotosíntesis", "SEARCH", "fotosíntesis"),
    ("cuál es la capital de Francia", "SEARCH", "capital de francia"),
    ("cuánto mide el Everest", "SEARCH", "cuánto mide el everest"),
    // tu gente (conocimiento propio, sin internet)
    ("quién es Alba", "SPEAK", "alba es el Amor"),
    ("quién es mi amor", "SPEAK", "alba es el Amor"),
    ("quién es Yang", "SPEAK", "yang es su mejor amigo"),
    // hora / fecha / batería / notificaciones
    ("qué hora es", "SPEAK", "@hora"),
    ("dime la hora", "SPEAK", "@hora"),
    ("me puedes decir la hora", "SPEAK", "@hora"),
    ("la hora", "SPEAK", "@hora"),
    ("qué día es hoy", "SPEAK", "Hoy es"),
    ("cuánta batería me queda", "BATTERY", ""),
    ("qué batería tengo", "BATTERY", ""),
    ("cómo está la batería", "BATTERY", ""),
    ("dime la batería", "BATTERY", ""),
    ("qué notificaciones tengo", "READ_NOTIFS", ""),
    ("léeme los mensajes", "READ_NOTIFS", ""),
    ("tengo mensajes nuevos", "READ_NOTIFS", ""),
    // avisos
    ("desactiva los avisos", "AVISOS_OFF", ""),
    ("activa los avisos", "AVISOS_ON", ""),
    ("no me avises", "AVISOS_OFF", ""),
    ("no quiero más avisos", "AVISOS_OFF", ""),
    ("avísame cuando llegue una notificación", "AVISOS_ON", ""),
    ("silencia las notificaciones", "AVISOS_OFF", ""),
    // apagar (incluye cómo lo parte a veces el reconocedor de voz)
    ("apágate", "STOP_SERVICE", ""),
    ("podrías apagarte", "STOP_SERVICE", ""),
    ("desactívate", "STOP_SERVICE", ""),
    ("deja de escuchar", "STOP_SERVICE", ""),
    ("para de escuchar", "STOP_SERVICE", ""),
    ("cállate", "STOP_SERVICE", ""),
    ("detente", "STOP_SERVICE", ""),
    ("cierra eve", "STOP_SERVICE", ""),
    ("a pagate", "STOP_SERVICE", ""),
    ("apaga te", "STOP_SERVICE", ""),
    ("apaga la luz", "SPEAK", "No te he entendido"),
    ("apaga telefono", "SPEAK", "No te he entendido"),
    // charla
    ("quién eres", "SPEAK", "Soy EV"),
    ("quién soy", "SPEAK", "Eres Vito"),
    ("cómo te llamas", "SPEAK", "Me llamo EV"),
    ("hola", "SPEAK", "Hola Vito"),
    ("buenos días", "SPEAK", "Hola Vito"),
    ("gracias", "SPEAK", "De nada"),
    ("qué puedes hacer", "SPEAK", "Puedo"),
];

fn cumple(cmd: &str, esperado: &str, a: &Accion) -> bool {
    if a.cmd != cmd {
        return false;
    }
    match cmd {
        "SPEAK" if esperado == "@hora" => {
            a.reply.starts_with("Son las") || a.reply.starts_with("Es la")
        }
        "SPEAK" => a.reply.starts_with(esperado),
        "SPOTIFY" | "CALL" | "SEARCH" => a.param.to_lowercase() == esperado.to_lowercase(),
        _ => true,
    }
}

pub struct Informe {
    pub total: usize,
    pub fallos: Vec<String>,
}

pub fn ejecutar() -> Informe {
    let mut fallos = Vec::new();
    for (frase, cmd, esperado) in CASOS {
        let a = procesar(frase, "Vito");
        if !cumple(cmd, esperado, &a) {
            fallos.push(format!(
                "\"{}\"\n      esperaba {} / {:?}\n      obtuvo   {} / param={:?} reply={:?}",
                frase, cmd, esperado, a.cmd, a.param, a.reply
            ));
        }
    }
    Informe { total: CASOS.len(), fallos }
}
