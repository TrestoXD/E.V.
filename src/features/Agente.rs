//! Agente de EV: recibe la frase analizada (nlu) y elige una herramienta.
//!
//! Cada herramienta DECLARA cuándo se activa (verbos, sustantivos, si es una
//! consulta) y trae su manejador. Para añadir una función nueva basta con
//! escribir un manejador y una entrada en `HERRAMIENTAS`.

use crate::features::nlu::{self, Frase};
use crate::features::personas;
use chrono::{Datelike, Local, Timelike};
use serde::Serialize;

#[derive(Serialize, Debug, Clone)]
pub struct Accion {
    pub cmd: String,
    pub param: String,
    pub reply: String,
}

impl Accion {
    pub fn nueva(cmd: &str, param: &str, reply: &str) -> Self {
        Accion { cmd: cmd.into(), param: param.into(), reply: reply.into() }
    }
    pub fn habla(texto: impl Into<String>) -> Self {
        Accion { cmd: "SPEAK".into(), param: String::new(), reply: texto.into() }
    }
}

pub struct Contexto<'a> {
    pub usuario: &'a str,
}

pub struct Herramienta {
    pub nombre: &'static str,
    /// Lo que EV dice cuando le preguntas "¿qué puedes hacer?" (vacío = no se menciona).
    pub descripcion: &'static str,
    /// Lemas de verbo que la activan (vacío = no depende del verbo).
    pub verbos: &'static [&'static str],
    /// Sustantivos que la activan (vacío = no depende de ellos).
    pub nombres: &'static [&'static str],
    /// Solo se activa si la frase es una consulta (pregunta o verbo de consulta).
    pub consulta: bool,
    /// Devuelve None si, mirando los detalles, la frase no era para ella.
    pub manejar: fn(&Frase, &Contexto) -> Option<Accion>,
}

pub static HERRAMIENTAS: &[Herramienta] = &[
    Herramienta {
        nombre: "identidad",
        descripcion: "",
        verbos: &["ser", "llamar"],
        nombres: &[],
        consulta: true,
        manejar: h_identidad,
    },
    Herramienta {
        nombre: "saludo",
        descripcion: "",
        verbos: &[],
        nombres: &["hola", "buenas", "buenos", "buen", "gracias"],
        consulta: false,
        manejar: h_saludo,
    },
    Herramienta {
        nombre: "hora",
        descripcion: "decirte la hora",
        verbos: &[],
        nombres: &["hora", "horas"],
        consulta: true,
        manejar: h_hora,
    },
    Herramienta {
        nombre: "fecha",
        descripcion: "decirte la fecha",
        verbos: &[],
        nombres: &["fecha", "dia"],
        consulta: true,
        manejar: h_fecha,
    },
    Herramienta {
        nombre: "bateria",
        descripcion: "decirte la batería",
        verbos: &[],
        nombres: &["bateria", "carga"],
        consulta: true,
        manejar: h_bateria,
    },
    Herramienta {
        nombre: "notificaciones",
        descripcion: "leerte las notificaciones",
        verbos: &[],
        nombres: &["notificacion", "notificaciones", "mensaje", "mensajes", "aviso", "avisos"],
        consulta: true,
        manejar: h_notificaciones,
    },
    Herramienta {
        nombre: "avisos",
        descripcion: "activar o desactivar los avisos de notificaciones",
        verbos: &[
            "activar", "desactivar", "quitar", "silenciar", "callar", "parar", "apagar",
            "encender", "poner", "dejar",
        ],
        nombres: &["notificacion", "notificaciones", "mensaje", "mensajes", "aviso", "avisos"],
        consulta: false,
        manejar: h_avisos,
    },
    Herramienta {
        nombre: "avisos_verbo",
        descripcion: "",
        verbos: &["avisar", "notificar"],
        nombres: &[],
        consulta: false,
        manejar: h_avisos_verbo,
    },
    Herramienta {
        nombre: "apagar",
        descripcion: "desactivarme cuando me lo pidas",
        verbos: &["apagar", "desactivar", "cerrar", "detener", "parar", "callar", "silenciar", "dejar"],
        nombres: &[],
        consulta: false,
        manejar: h_apagar,
    },
    Herramienta {
        nombre: "musica",
        descripcion: "poner música en Spotify",
        verbos: &["poner", "reproducir", "escuchar", "tocar"],
        nombres: &[],
        consulta: false,
        manejar: h_musica,
    },
    Herramienta {
        nombre: "llamar",
        descripcion: "llamar a tus contactos",
        verbos: &["llamar", "telefonear"],
        nombres: &[],
        consulta: false,
        manejar: h_llamar,
    },
    Herramienta {
        nombre: "buscar",
        descripcion: "buscar información",
        verbos: &["buscar", "investigar", "averiguar", "consultar"],
        nombres: &[],
        consulta: false,
        manejar: h_buscar,
    },
    Herramienta {
        nombre: "definicion",
        descripcion: "",
        verbos: &["ser"],
        nombres: &[],
        consulta: true,
        manejar: h_definicion,
    },
    Herramienta {
        nombre: "ayuda",
        descripcion: "",
        verbos: &["hacer", "ayudar", "saber"],
        nombres: &[],
        consulta: false,
        manejar: h_ayuda,
    },
];

// ---------------------------------------------------------------- despacho

fn puntuar(h: &Herramienta, f: &Frase) -> Option<u32> {
    let verbo_ok = !h.verbos.is_empty() && f.lema().map_or(false, |l| h.verbos.contains(&l));
    let nombre_ok = !h.nombres.is_empty() && f.tiene_nombre(h.nombres);

    match (h.verbos.is_empty(), h.nombres.is_empty()) {
        (false, false) => {
            if !(verbo_ok && nombre_ok) {
                return None;
            }
        }
        (false, true) => {
            if !verbo_ok {
                return None;
            }
        }
        (true, false) => {
            if !nombre_ok {
                return None;
            }
        }
        (true, true) => return None,
    }
    if h.consulta && !f.es_consulta() {
        return None;
    }
    Some(if verbo_ok { 2 } else { 0 } + if nombre_ok { 3 } else { 0 })
}

/// El reconocedor de voz a veces parte las palabras sueltas ("a pagate",
/// "apaga te", "des activate"). Unimos palabras contiguas para reconocerlas.
fn es_orden_de_apagado(f: &Frase) -> bool {
    const FORMAS: &[&str] = &[
        "apagate", "apagarte", "desactivate", "desactivarte", "callate", "detente", "cierrate",
    ];
    let n: Vec<&str> = f.tokens.iter().map(|t| t.n.as_str()).collect();
    for i in 0..n.len() {
        if FORMAS.contains(&n[i]) {
            return true;
        }
        if i + 1 < n.len() && FORMAS.contains(&format!("{}{}", n[i], n[i + 1]).as_str()) {
            return true;
        }
    }
    false
}

/// Cómo ha razonado el agente: sirve para depurar desde el terminal.
pub struct Traza {
    pub frase: Frase,
    /// Herramientas que encajaban con la frase y su puntuación.
    pub candidatas: Vec<(&'static str, u32)>,
    /// La herramienta que al final respondió (si fue una).
    pub herramienta: Option<&'static str>,
    /// "apagado", "herramienta", "pregunta-general" o "no-entendido".
    pub via: &'static str,
}

pub fn procesar(prompt: &str, usuario: &str) -> Accion {
    procesar_con_traza(prompt, usuario).0
}

pub fn procesar_con_traza(prompt: &str, usuario: &str) -> (Accion, Traza) {
    let f = nlu::analizar(prompt);
    let ctx = Contexto { usuario };

    if f.tokens.is_empty() {
        let t = Traza { frase: f, candidatas: vec![], herramienta: None, via: "no-entendido" };
        return (Accion::habla("No he escuchado nada."), t);
    }
    if es_orden_de_apagado(&f) {
        let a = Accion::nueva("STOP_SERVICE", "", "Desactivándome, hasta luego.");
        let t = Traza { frase: f, candidatas: vec![], herramienta: Some("apagar"), via: "apagado" };
        return (a, t);
    }

    let mut candidatas: Vec<(u32, usize)> = HERRAMIENTAS
        .iter()
        .enumerate()
        .filter_map(|(i, h)| puntuar(h, &f).map(|p| (p, i)))
        .collect();
    candidatas.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let nombres: Vec<(&'static str, u32)> =
        candidatas.iter().map(|(p, i)| (HERRAMIENTAS[*i].nombre, *p)).collect();

    for (_, i) in &candidatas {
        if let Some(a) = (HERRAMIENTAS[*i].manejar)(&f, &ctx) {
            let t = Traza {
                frase: f,
                candidatas: nombres,
                herramienta: Some(HERRAMIENTAS[*i].nombre),
                via: "herramienta",
            };
            return (a, t);
        }
    }

    // Una pregunta que ninguna herramienta resuelve se busca en internet.
    if f.pregunta.is_some() {
        let a = Accion::nueva("SEARCH", &f.texto_completo(), "");
        let t = Traza { frase: f, candidatas: nombres, herramienta: None, via: "pregunta-general" };
        return (a, t);
    }
    let a = Accion::habla(format!("No te he entendido. He oído: {}", prompt.trim()));
    let t = Traza { frase: f, candidatas: nombres, herramienta: None, via: "no-entendido" };
    (a, t)
}

// ---------------------------------------------------------------- utilidades

fn quitar_inicio(texto: &str, palabras: &[&str]) -> String {
    let toks: Vec<&str> = texto.split_whitespace().collect();
    let mut i = 0;
    while i + 1 < toks.len() && palabras.contains(&nlu::normalizar(toks[i]).as_str()) {
        i += 1;
    }
    toks[i..].join(" ")
}

fn quitar_frases(toks: &mut Vec<String>, frases: &[&[&str]]) {
    loop {
        let mut quitado = false;
        for fr in frases {
            let k = fr.len();
            if toks.len() < k {
                continue;
            }
            for i in 0..=(toks.len() - k) {
                if (0..k).all(|j| nlu::normalizar(&toks[i + j]) == fr[j]) {
                    toks.drain(i..i + k);
                    quitado = true;
                    break;
                }
            }
            if quitado {
                break;
            }
        }
        if !quitado {
            break;
        }
    }
}

const DETERMINANTES: &[&str] = &["el", "la", "los", "las", "un", "una", "unos", "unas", "mi", "mis", "tu"];
const GENERICOS_MUSICA: &[&str] = &[
    "algo", "cancion", "canciones", "tema", "temas", "musica", "disco", "album", "artista", "grupo",
    "poco", "playlist", "lista",
];
const APPS: &[&str] = &["spotify", "youtube", "deezer", "tidal"];

/// "la canción de Queen" -> "queen"; "algo de música clásica" -> "música clásica"
fn limpiar_tema_musical(tema: &str) -> String {
    let toks: Vec<&str> = tema.split_whitespace().collect();
    let mut i = 0;
    if i < toks.len() && DETERMINANTES.contains(&nlu::normalizar(toks[i]).as_str()) {
        i += 1;
    }
    if i < toks.len() && GENERICOS_MUSICA.contains(&nlu::normalizar(toks[i]).as_str()) {
        i += 1;
    }
    if i < toks.len() && ["de", "del"].contains(&nlu::normalizar(toks[i]).as_str()) {
        i += 1;
    }
    let r = toks[i..].join(" ");
    if r.is_empty() {
        tema.to_string()
    } else {
        r
    }
}

fn limpiar_busqueda(texto: &str) -> String {
    let mut t: Vec<String> = texto.split_whitespace().map(String::from).collect();
    quitar_frases(
        &mut t,
        &[
            &["en", "internet"],
            &["en", "google"],
            &["en", "la", "web"],
            &["por", "internet"],
            &["en", "duckduckgo"],
        ],
    );
    quitar_inicio(
        &t.join(" "),
        &[
            "informacion", "info", "datos", "algo", "sobre", "acerca", "de", "del", "la", "el", "los",
            "las", "un", "una", "unos", "unas",
        ],
    )
}

// ---------------------------------------------------------------- hora y fecha

fn hora_hablada() -> String {
    let ahora = Local::now();
    let (h, m) = (ahora.hour(), ahora.minute());
    let h12 = match h % 12 {
        0 => 12,
        x => x,
    };
    let mut s = if h12 == 1 { "Es la una".to_string() } else { format!("Son las {}", h12) };
    if m == 0 {
        s.push_str(" en punto");
    } else {
        s.push_str(&format!(" y {}", m));
    }
    let periodo = match h {
        0..=5 => "de la madrugada",
        6..=11 => "de la mañana",
        12..=13 => "del mediodía",
        14..=19 => "de la tarde",
        _ => "de la noche",
    };
    format!("{} {}", s, periodo)
}

fn fecha_hablada() -> String {
    const DIAS: [&str; 7] = ["lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo"];
    const MESES: [&str; 12] = [
        "enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre",
        "octubre", "noviembre", "diciembre",
    ];
    let a = Local::now();
    format!(
        "Hoy es {} {} de {} de {}",
        DIAS[a.weekday().num_days_from_monday() as usize],
        a.day(),
        MESES[a.month0() as usize],
        a.year()
    )
}

// ---------------------------------------------------------------- manejadores

fn h_identidad(f: &Frase, c: &Contexto) -> Option<Accion> {
    let p = f.pregunta.as_deref()?;
    if f.tiene_token("eres") && (p == "quien" || p == "que") {
        return Some(Accion::habla("Soy EV, tu asistente personal de manos libres."));
    }
    if f.tiene_token("soy") && p == "quien" {
        return Some(Accion::habla(format!("Eres {}, es un placer ayudarte.", c.usuario)));
    }
    if f.lema() == Some("llamar") && p == "como" && f.tiene_token("te") {
        return Some(Accion::habla("Me llamo EV."));
    }
    None
}

fn h_saludo(f: &Frase, c: &Contexto) -> Option<Accion> {
    if f.verbo.is_some() || f.contenido.len() > 3 {
        return None;
    }
    if f.tiene_nombre(&["gracias"]) {
        return Some(Accion::habla(format!("De nada, {}.", c.usuario)));
    }
    Some(Accion::habla(format!("Hola {}, ¿en qué puedo ayudarte?", c.usuario)))
}

fn h_hora(_f: &Frase, _c: &Contexto) -> Option<Accion> {
    Some(Accion::habla(hora_hablada()))
}

fn h_fecha(_f: &Frase, _c: &Contexto) -> Option<Accion> {
    Some(Accion::habla(fecha_hablada()))
}

fn h_bateria(_f: &Frase, _c: &Contexto) -> Option<Accion> {
    Some(Accion::nueva("BATTERY", "", ""))
}

fn h_notificaciones(f: &Frase, _c: &Contexto) -> Option<Accion> {
    // "no quiero más avisos": negación sin verbo de consulta
    if f.negada && f.verbo.is_none() {
        return Some(Accion::nueva("AVISOS_OFF", "", "Avisos desactivados."));
    }
    Some(Accion::nueva("READ_NOTIFS", "", ""))
}

fn h_avisos(f: &Frase, _c: &Contexto) -> Option<Accion> {
    let apagar = f.negada
        || matches!(
            f.lema(),
            Some("desactivar" | "quitar" | "silenciar" | "callar" | "parar" | "apagar" | "dejar")
        );
    Some(if apagar {
        Accion::nueva("AVISOS_OFF", "", "Avisos desactivados.")
    } else {
        Accion::nueva("AVISOS_ON", "", "Avisos activados.")
    })
}

fn h_avisos_verbo(f: &Frase, _c: &Contexto) -> Option<Accion> {
    // "no me avises" / "avísame cuando llegue un mensaje"
    let habla_de_avisos = f.tiene_nombre(&["notificacion", "notificaciones", "mensaje", "mensajes", "aviso", "avisos"]);
    if f.negada {
        return Some(Accion::nueva("AVISOS_OFF", "", "Avisos desactivados."));
    }
    if habla_de_avisos {
        return Some(Accion::nueva("AVISOS_ON", "", "Avisos activados."));
    }
    None
}

fn h_apagar(f: &Frase, _c: &Contexto) -> Option<Accion> {
    let v = f.verbo.as_ref()?;
    let reflexivo = v.clitico.iter().any(|c| *c == "te" || *c == "se");
    let relleno = ["ya", "ahora", "ahi", "aqui", "gracias"];
    let sin_objeto = f.contenido.iter().all(|t| relleno.contains(&t.n.as_str()));
    let habla_de_si = f.tiene_nombre(&["eve", "eva", "ev", "ebe", "asistente", "escuchar", "escuchando"]);
    if reflexivo || sin_objeto || habla_de_si {
        return Some(Accion::nueva("STOP_SERVICE", "", "Desactivándome, hasta luego."));
    }
    None
}

fn h_musica(f: &Frase, _c: &Contexto) -> Option<Accion> {
    let mut tema = f.tema().to_string();
    if tema.is_empty() {
        if let Some(a) = f.arg("a") {
            tema = a.texto.clone();
        }
    }
    if let Some(en) = f.arg("en") {
        let mut palabras = en.texto.split_whitespace();
        let primera = palabras.next().unwrap_or("");
        let resto: Vec<&str> = palabras.collect();
        let app = nlu::normalizar(primera);
        if APPS.contains(&app.as_str()) {
            if app != "spotify" {
                return Some(Accion::habla(format!(
                    "De momento solo sé poner música en Spotify, no en {}.",
                    primera
                )));
            }
            if !resto.is_empty() {
                tema = format!("{} {}", tema, resto.join(" ")).trim().to_string();
            }
        } else {
            tema = format!("{} en {}", tema, en.texto).trim().to_string();
        }
    }
    if tema.is_empty() {
        return Some(Accion::habla("¿Qué quieres escuchar?"));
    }
    // "poner" es genérico ("pon una alarma", "pon la tele"): solo es música si
    // nombras la app, una palabra musical, o un nombre propio sin artículo.
    if f.lema() == Some("poner") && f.arg("en").is_none() {
        let primera = tema.split_whitespace().next().map(nlu::normalizar).unwrap_or_default();
        let tiene_articulo = DETERMINANTES.contains(&primera.as_str());
        let suena_a_musica = tema
            .split_whitespace()
            .any(|w| GENERICOS_MUSICA.contains(&nlu::normalizar(w).as_str()));
        if tiene_articulo && !suena_a_musica {
            return None;
        }
    }
    let q = limpiar_tema_musical(&tema);
    Some(Accion::nueva("SPOTIFY", &q, &format!("Poniendo {} en Spotify", q)))
}

fn h_llamar(f: &Frase, _c: &Contexto) -> Option<Accion> {
    if f.pregunta.is_some() {
        return None;
    }
    let bruto = f.arg("a").map(|a| a.texto.clone()).unwrap_or_else(|| f.tema().to_string());
    let nombre = quitar_inicio(&bruto, &["a", "mi", "mis", "el", "la", "los", "las"]);
    if nombre.is_empty() {
        return Some(Accion::habla("¿A quién quieres que llame?"));
    }
    Some(Accion::nueva("CALL", &nombre, &format!("Llamando a {}", nombre)))
}

fn h_buscar(f: &Frase, _c: &Contexto) -> Option<Accion> {
    let q = limpiar_busqueda(&f.texto_libre());
    if q.is_empty() {
        return Some(Accion::habla("¿Qué quieres que busque?"));
    }
    Some(Accion::nueva("SEARCH", &q, ""))
}

fn h_definicion(f: &Frase, _c: &Contexto) -> Option<Accion> {
    // "quién es Messi", "qué es la fotosíntesis", "cuál es la capital de Francia"
    let q = quitar_inicio(&f.texto_libre(), &["el", "la", "los", "las", "un", "una", "unos", "unas"]);
    if q.is_empty() {
        return None;
    }
    // Primero lo que EV sabe de tu gente; si no, internet.
    if let Some(r) = personas::buscar(&q) {
        return Some(Accion::habla(r));
    }
    Some(Accion::nueva("SEARCH", &q, ""))
}

fn h_ayuda(f: &Frase, _c: &Contexto) -> Option<Accion> {
    let pide_ayuda = f.lema() == Some("ayudar") || f.tiene_token("hacer");
    if !pide_ayuda {
        return None;
    }
    let cosas: Vec<&str> = HERRAMIENTAS
        .iter()
        .map(|h| h.descripcion)
        .filter(|d| !d.is_empty())
        .collect();
    let texto = match cosas.split_last() {
        Some((ultima, resto)) if !resto.is_empty() => format!("{} y {}", resto.join(", "), ultima),
        Some((ultima, _)) => ultima.to_string(),
        None => String::new(),
    };
    Some(Accion::habla(format!("Puedo {}.", texto)))
}
