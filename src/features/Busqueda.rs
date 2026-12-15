//! Respuestas rápidas en español.
//!
//! 1) Wikipedia en español (resumen del artículo más relevante).
//! 2) DuckDuckGo como respaldo.
//! Aquí solo hay construcción de URLs y lectura de las respuestas JSON; la
//! petición de red está en lib.rs. Así se puede probar sin conexión.

use serde_json::Value;

fn codificar(q: &str) -> String {
    q.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            b' ' => "+".to_string(),
            _ => format!("%{:02X}", b),
        })
        .collect()
}

pub fn url_wikipedia(query: &str) -> String {
    format!(
        "https://es.wikipedia.org/w/api.php?action=query&generator=search&gsrsearch={}\
         &gsrlimit=1&prop=extracts&exintro=1&explaintext=1&exsentences=2&redirects=1\
         &format=json&formatversion=2",
        codificar(query)
    )
}

pub fn url_duckduckgo(query: &str) -> String {
    format!(
        "https://api.duckduckgo.com/?q={}&format=json&no_html=1&skip_disambig=1&kl=es-es",
        codificar(query)
    )
}

/// Deja el texto listo para que lo lea el sintetizador de voz.
pub fn limpiar_extracto(texto: &str) -> String {
    // Los paréntesis largos o sin cifras (pronunciaciones, "en inglés: ...") sobran;
    // los cortos con cifras son fechas ("Rosario, 24 de junio de 1987") y se conservan.
    let mut salida = String::new();
    let mut dentro = String::new();
    let mut prof = 0;
    for c in texto.chars() {
        match c {
            '(' | '[' => {
                prof += 1;
                if prof == 1 {
                    dentro.clear();
                }
            }
            ')' | ']' if prof > 0 => {
                prof -= 1;
                if prof == 0 && dentro.len() <= 80 && dentro.chars().any(|d| d.is_ascii_digit()) {
                    salida.push_str(&format!(", {},", dentro.trim()));
                }
            }
            _ if prof > 0 => dentro.push(c),
            _ => salida.push(c),
        }
    }
    let mut limpio = salida
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(" ,", ",")
        .replace(" .", ".")
        .replace(",,", ",")
        .replace(",.", ".");

    // Recorta al final de una frase si es demasiado largo
    if limpio.chars().count() > 320 {
        let corte: String = limpio.chars().take(320).collect();
        limpio = match corte.rfind('.') {
            Some(i) if i > 80 => corte[..=i].to_string(),
            _ => corte,
        };
    }
    limpio
}

pub fn resumen_wikipedia(json: &Value) -> Option<String> {
    let pagina = json["query"]["pages"].as_array()?.first()?;
    let extracto = pagina["extract"].as_str()?.trim();
    if extracto.is_empty() || extracto.contains("puede referirse a") {
        return None;
    }
    let r = limpiar_extracto(extracto);
    if r.is_empty() {
        None
    } else {
        Some(r)
    }
}

pub fn resumen_duckduckgo(json: &Value) -> Option<String> {
    if let Some(r) = json["Answer"].as_str().filter(|s| !s.trim().is_empty()) {
        return Some(r.to_string());
    }
    let abs = json["AbstractText"].as_str().filter(|s| !s.trim().is_empty())?;
    Some(limpiar_extracto(abs.split(". ").next().unwrap_or(abs)))
}
