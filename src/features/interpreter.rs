#[derive(Debug, Clone)]
pub enum TipoRespuesta {
    Buscar(String),
    Persona(String),
    Hora,
    Fecha,
    Spotify(String),
    Llamar(String),
    LeerNotificaciones,
    Hablar(String), // Sustituye a los println! para que Piper lo lea en voz alta
    Bateria,
}

fn normalizar(texto: &str) -> String {
    texto
        .to_lowercase()
        .replace(['¿', '?', '¡', '!', ',', '.', ';', ':'], "")
        .replace('á', "a")
        .replace('é', "e")
        .replace('í', "i")
        .replace('ó', "o")
        .replace('ú', "u")
}

pub fn get_function(prompt: &str, username: &str) -> TipoRespuesta {
    let limpio = normalizar(prompt);
    let words: Vec<&str> = limpio.split_whitespace().collect();

    if words.is_empty() {
        return TipoRespuesta::Hablar(format!("No te he entendido. He oído: {}", prompt));
    }

    if limpio.contains("bateria") { return TipoRespuesta::Bateria; }
    if limpio.contains("que hora") || limpio.contains("la hora") { return TipoRespuesta::Hora; }
    if limpio.contains("notificacion") { return TipoRespuesta::LeerNotificaciones; }
    let w0 = words[0];
    let w1 = words.get(1).copied().unwrap_or("");
    let resto_desde_1 = if words.len() > 1 { words[1..].join(" ") } else { String::new() };
    let resto_desde_2 = if words.len() > 2 { words[2..].join(" ") } else { String::new() };

    let interrogativas = ["quien", "quienes", "que", "cuando", "donde", "como", "cual", "cuanto"];
    let verbo_poder = ["puedes", "podrias"];
    let verbo_poner = ["pon", "ponme", "poner", "reproduce", "abre", "abreme"];
    let verbo_llamar = ["llama", "llamar", "llamame"];
    let verbo_buscar = ["busca", "buscar", "buscame"];

    if interrogativas.contains(&w0) {
        match w0 {
            "quien" => match w1 {
                "eres" => TipoRespuesta::Hablar(
                    "Mi nombre es EV, tu asistente personal manos libres.".into(),
                ),
                "soy" => TipoRespuesta::Hablar(format!(
                    "Eres {}, es un placer ayudarte.",
                    username
                )),
                "es" if !resto_desde_2.is_empty() => TipoRespuesta::Persona(resto_desde_2),
                _ => TipoRespuesta::Buscar(limpio),
            },
            "que" => {
                if w1 == "hora" {
                    TipoRespuesta::Hora
                } else if w1 == "dia" {
                    TipoRespuesta::Fecha
                } else if limpio.contains("notificacion") || limpio.contains("mensaje") {
                    TipoRespuesta::LeerNotificaciones
                } else {
                    TipoRespuesta::Buscar(limpio)
                }
            }
            _ => TipoRespuesta::Buscar(limpio),
        }
    } else if verbo_poder.contains(&w0) {
        if verbo_poner.contains(&w1) {
            TipoRespuesta::Spotify(resto_desde_2.replace("en spotify", "").trim().to_string())
        } else if verbo_llamar.contains(&w1) {
            TipoRespuesta::Llamar(resto_desde_2.strip_prefix("a ").unwrap_or(&resto_desde_2).to_string())
        } else if verbo_buscar.contains(&w1) {
            TipoRespuesta::Buscar(resto_desde_2)
        } else {
            TipoRespuesta::Hablar(format!("No te he entendido. He oído: {}", prompt))
        }
    } else if verbo_poner.contains(&w0) {
        let query = resto_desde_1.replace("en spotify", "").trim().to_string();
        TipoRespuesta::Spotify(if query.is_empty() { "spotify".into() } else { query })
    } else if verbo_llamar.contains(&w0) {
        let contacto = resto_desde_1.strip_prefix("a ").unwrap_or(&resto_desde_1).to_string();
        TipoRespuesta::Llamar(contacto)
    } else if verbo_buscar.contains(&w0) {
        TipoRespuesta::Buscar(resto_desde_1)
    } else {
        TipoRespuesta::Hablar(format!("No te he entendido. He oído: {}", prompt))
    }
}
