//! Terminal de pruebas de EV.
//! Escribe una frase y mira cómo la entiende: análisis sintáctico, herramienta
//! elegida y acción resultante. Las acciones de Android se simulan.
//!
//!   cargo run                       -> modo interactivo
//!   cargo run -- "pon queen"        -> una sola frase
//!   cargo run -- --probar           -> batería de frases (código de salida 1 si falla)
//!   cargo run -- --ayuda            -> todas las opciones

use ev_core::features::agente::{self, Accion, Traza};
use ev_core::features::{asistente, pruebas};
use std::io::{self, BufRead, Write};

struct Ajustes {
    color: bool,
    analisis: bool,
    red: bool,
    usuario: String,
}

fn main() {
    let mut aj = Ajustes {
        color: colores_por_defecto(),
        analisis: true,
        red: true,
        usuario: "Vito".to_string(),
    };
    let mut frase_unica: Vec<String> = Vec::new();
    let mut probar = false;

    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--probar" => probar = true,
            "--usuario" => {
                if let Some(n) = args.next() {
                    aj.usuario = n;
                }
            }
            "--color" => aj.color = true,
            "--sin-color" => aj.color = false,
            "--sin-red" => aj.red = false,
            "--sin-analisis" => aj.analisis = false,
            "-h" | "--ayuda" => {
                ayuda_cli();
                return;
            }
            otro => frase_unica.push(otro.to_string()),
        }
    }

    if probar {
        std::process::exit(if ejecutar_pruebas(&aj) { 0 } else { 1 });
    }
    if !frase_unica.is_empty() {
        procesar_linea(&frase_unica.join(" "), &aj);
        return;
    }
    repl(aj);
}

// ---------------------------------------------------------------- interfaz

fn colores_por_defecto() -> bool {
    if std::env::var_os("NO_COLOR").is_some() {
        return false;
    }
    if cfg!(windows) {
        // Windows Terminal y la mayoría de terminales modernos lo indican así.
        // Si ves símbolos raros, usa --sin-color o `:color` dentro del terminal.
        return std::env::var_os("WT_SESSION").is_some()
            || std::env::var_os("TERM").is_some()
            || std::env::var_os("ANSICON").is_some();
    }
    true
}

fn c(aj: &Ajustes, codigo: &str, texto: &str) -> String {
    if aj.color {
        format!("\x1b[{}m{}\x1b[0m", codigo, texto)
    } else {
        texto.to_string()
    }
}

fn banner(aj: &Ajustes) {
    println!("Hola, mi nombre es:");
    println!("====================================");
    println!(
        r#"
    _______    __
   / ____/ |  / /
  / __/  | | / /
 / /____ | |/ /
/_____(_)|___(_)
"#
    );
    println!("====================================");
    println!(
        "{}",
        c(aj, "90", "Terminal de pruebas. Escribe una frase, o :ayuda para ver los comandos.")
    );
    println!();
}

fn ayuda_cli() {
    println!(
        "ev - terminal de pruebas de EV

USO:
  ev                    modo interactivo
  ev \"frase\"            analiza una sola frase y termina
  ev --probar           ejecuta la batería de frases (sale con código 1 si alguna falla)

OPCIONES:
  --usuario NOMBRE      nombre del usuario (por defecto Vito)
  --sin-red             no hace búsquedas en internet
  --sin-analisis        oculta el análisis sintáctico
  --color / --sin-color fuerza o quita los colores"
    );
}

fn ayuda_repl(aj: &Ajustes) {
    println!("  Escribe cualquier frase para ver cómo la entiende EV.");
    println!("  Comandos (empiezan por dos puntos):");
    println!("    :herramientas   lista las herramientas que tiene EV");
    println!("    :probar         ejecuta la batería de frases");
    println!("    :analisis       muestra/oculta el análisis   (ahora: {})", si_no(aj.analisis));
    println!("    :red            activa/desactiva internet    (ahora: {})", si_no(aj.red));
    println!("    :color          activa/desactiva colores     (ahora: {})", si_no(aj.color));
    println!("    :usuario NOMBRE cambia el nombre             (ahora: {})", aj.usuario);
    println!("    :salir          termina (también 'salir' o Ctrl+D)");
}

fn si_no(b: bool) -> &'static str {
    if b { "sí" } else { "no" }
}

// ---------------------------------------------------------------- bucle

fn repl(mut aj: Ajustes) {
    banner(&aj);
    let stdin = io::stdin();
    loop {
        print!("{} ", c(&aj, "1;36", ">"));
        io::stdout().flush().ok();

        let mut linea = String::new();
        match stdin.lock().read_line(&mut linea) {
            Ok(0) | Err(_) => break, // fin de entrada (Ctrl+D / tubería)
            Ok(_) => {}
        }
        let linea = linea.trim();
        if linea.is_empty() {
            continue;
        }
        if let Some(cmd) = linea.strip_prefix(':') {
            if !comando(cmd.trim(), &mut aj) {
                break;
            }
            continue;
        }
        if matches!(linea.to_lowercase().as_str(), "salir" | "exit" | "quit") {
            break;
        }
        if !procesar_linea(linea, &aj) {
            break;
        }
        println!();
    }
    println!("Hasta luego.");
}

/// Devuelve false si hay que salir.
fn comando(cmd: &str, aj: &mut Ajustes) -> bool {
    let (nombre, resto) = match cmd.split_once(' ') {
        Some((n, r)) => (n, r.trim()),
        None => (cmd, ""),
    };
    match nombre {
        "salir" | "q" | "exit" => return false,
        "ayuda" | "?" | "h" => ayuda_repl(aj),
        "analisis" => {
            aj.analisis = !aj.analisis;
            println!("  Análisis: {}", si_no(aj.analisis));
        }
        "red" => {
            aj.red = !aj.red;
            println!("  Internet: {}", si_no(aj.red));
        }
        "color" => {
            aj.color = !aj.color;
            println!("  Colores: {}", si_no(aj.color));
        }
        "usuario" => {
            if resto.is_empty() {
                println!("  Usuario actual: {}", aj.usuario);
            } else {
                aj.usuario = resto.to_string();
                println!("  Usuario: {}", aj.usuario);
            }
        }
        "herramientas" | "tools" => listar_herramientas(aj),
        "probar" | "test" => {
            ejecutar_pruebas(aj);
        }
        otro => println!("  Comando desconocido: :{}  (prueba :ayuda)", otro),
    }
    println!();
    true
}

fn listar_herramientas(aj: &Ajustes) {
    println!("  {} herramientas registradas:", agente::HERRAMIENTAS.len());
    for h in agente::HERRAMIENTAS {
        let verbos = if h.verbos.is_empty() { "-".to_string() } else { h.verbos.join("/") };
        let nombres = if h.nombres.is_empty() { "-".to_string() } else { h.nombres.join("/") };
        println!(
            "    {:<15} verbos: {}  |  palabras: {}{}",
            c(aj, "1", h.nombre),
            verbos,
            nombres,
            if h.consulta { "  |  solo consultas" } else { "" }
        );
    }
}

// ---------------------------------------------------------------- una frase

/// Devuelve false si EV se ha "apagado" (orden de apagar).
fn procesar_linea(linea: &str, aj: &Ajustes) -> bool {
    let (accion, traza) = agente::procesar_con_traza(linea, &aj.usuario);

    if aj.analisis {
        mostrar_analisis(&traza, aj);
    }

    let param = if accion.param.is_empty() {
        String::new()
    } else {
        format!("  param=\"{}\"", accion.param)
    };
    println!("  {} {}{}", c(aj, "33", "ACCION"), accion.cmd, param);

    // Las búsquedas se resuelven de verdad (si hay red); lo demás es del móvil.
    let final_ = if accion.cmd == "SEARCH" {
        if aj.red {
            println!("  {}", c(aj, "90", "buscando en Wikipedia / DuckDuckGo..."));
            asistente::resolver(accion.clone())
        } else {
            Accion::habla(format!("[sin red] buscaría: {}", accion.param))
        }
    } else {
        accion.clone()
    };

    if let Some(efecto) = efecto_android(&accion) {
        println!("  {} {}", c(aj, "90", "[en el móvil]"), c(aj, "90", &efecto));
    }
    if final_.reply.is_empty() {
        println!("{}", c(aj, "32", "EV> (en el móvil lo diría con voz)"));
    } else {
        println!("{} {}", c(aj, "1;32", "EV>"), final_.reply);
    }

    accion.cmd != "STOP_SERVICE"
}

fn efecto_android(a: &Accion) -> Option<String> {
    match a.cmd.as_str() {
        "SPOTIFY" => Some(format!("abriría Spotify y buscaría \"{}\"", a.param)),
        "CALL" => Some(format!("buscaría a \"{}\" en tus contactos y llamaría", a.param)),
        "BATTERY" => Some("leería el nivel de batería del teléfono".into()),
        "READ_NOTIFS" => Some("leería tus notificaciones activas".into()),
        "AVISOS_ON" => Some("activaría los avisos automáticos de notificaciones".into()),
        "AVISOS_OFF" => Some("desactivaría los avisos automáticos de notificaciones".into()),
        "STOP_SERVICE" => Some("detendría el servicio de voz".into()),
        _ => None,
    }
}

fn mostrar_analisis(t: &Traza, aj: &Ajustes) {
    let f = &t.frase;
    let verbo = match &f.verbo {
        Some(v) if v.clitico.is_empty() => v.lema.to_string(),
        Some(v) => format!("{} (+{})", v.lema, v.clitico.join("+")),
        None => "-".to_string(),
    };
    let pregunta = f.pregunta.clone().unwrap_or_else(|| "-".to_string());
    println!(
        "  {} pregunta: {}  |  verbo: {}  |  negada: {}",
        c(aj, "36", "ANALISIS"),
        pregunta,
        verbo,
        si_no(f.negada)
    );
    println!("            contenido: {}", f.texto_libre());
    for a in &f.args {
        let prep = if a.prep.is_empty() { "tema" } else { a.prep.as_str() };
        println!("              [{}] {}", prep, a.texto);
    }
    let cand = if t.candidatas.is_empty() {
        "ninguna".to_string()
    } else {
        t.candidatas
            .iter()
            .map(|(n, p)| format!("{}({})", n, p))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let quien = t.herramienta.map(|h| format!(" -> {}", h)).unwrap_or_default();
    println!("            candidatas: {}   via: {}{}", cand, t.via, quien);
}

// ---------------------------------------------------------------- batería de pruebas

fn ejecutar_pruebas(aj: &Ajustes) -> bool {
    let informe = pruebas::ejecutar();
    let fallan = informe.fallos.len();
    let bien = informe.total - fallan;
    for f in &informe.fallos {
        println!("  {} {}", c(aj, "31", "FALLA"), f);
    }
    let resumen = format!("{}/{} frases correctas", bien, informe.total);
    if fallan == 0 {
        println!("  {}", c(aj, "1;32", &resumen));
    } else {
        println!("  {}", c(aj, "1;31", &resumen));
    }
    fallan == 0
}
