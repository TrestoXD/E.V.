//! Punto de entrada único: entiende la frase (nlu + agente) y resuelve lo que
//! necesite internet. Lo usan tanto el móvil (android.rs) como el terminal (main.rs).

use crate::features::agente::{self, Accion};
use crate::features::busqueda;
use std::time::Duration;

fn obtener_json(url: &str) -> Option<serde_json::Value> {
    // Con tiempo límite: sin red, nada debe quedarse colgado.
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(5)))
        .build();
    let agente: ureq::Agent = config.into();

    let mut resp = agente
        .get(url)
        .header("User-Agent", "EV-Assistant/1.0 (asistente personal de voz)")
        .header("Accept-Language", "es-ES,es;q=0.9")
        .call()
        .ok()?;
    resp.body_mut().read_json::<serde_json::Value>().ok()
}

/// Respuesta rápida en español: primero Wikipedia (es), después DuckDuckGo.
pub fn buscar_respuesta(query: &str) -> String {
    if let Some(j) = obtener_json(&busqueda::url_wikipedia(query)) {
        if let Some(r) = busqueda::resumen_wikipedia(&j) {
            return r;
        }
    }
    if let Some(j) = obtener_json(&busqueda::url_duckduckgo(query)) {
        if let Some(r) = busqueda::resumen_duckduckgo(&j) {
            return r;
        }
    }
    "No he encontrado una respuesta rápida para eso.".into()
}

/// Si la acción es una búsqueda, la hace y la convierte en algo que decir.
pub fn resolver(mut accion: Accion) -> Accion {
    if accion.cmd == "SEARCH" {
        accion.reply = buscar_respuesta(&accion.param);
        accion.cmd = "SPEAK".into();
    }
    accion
}

/// Frase -> acción lista para ejecutar.
pub fn responder(prompt: &str, usuario: &str) -> Accion {
    resolver(agente::procesar(prompt, usuario))
}
