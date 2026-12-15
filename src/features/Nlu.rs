//! Comprensión sintáctica superficial del español hablado.
//!
//! Convierte una frase libre en una estructura:
//!   pregunta (qué, quién...) + verbo principal (lema) + argumentos por preposición
//! No usa listas de frases: reconoce el verbo en cualquiera de sus formas
//! (pon, ponme, ponerme, pongas...) y reparte el resto en complementos.
//! Sin dependencias externas.

use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Debug, Clone)]
pub struct Token {
    /// Original en minúsculas (con tildes), para usarlo en búsquedas y nombres.
    pub o: String,
    /// Normalizado (sin tildes), para comparar.
    pub n: String,
}

#[derive(Debug, Clone)]
pub struct Verbo {
    pub lema: &'static str,
    pub pos: usize,
    /// Pronombres pegados al verbo: "apágate" -> ["te"].
    pub clitico: Vec<&'static str>,
}

#[derive(Debug, Clone)]
pub struct Argumento {
    /// "" = complemento directo / tema; "a", "en", "para", "con", "desde", "hacia".
    pub prep: String,
    pub texto: String,
    pub norm: String,
}

#[derive(Debug, Clone)]
pub struct Frase {
    pub original: String,
    pub tokens: Vec<Token>,
    pub pregunta: Option<String>,
    pub verbo: Option<Verbo>,
    pub negada: bool,
    /// Tokens que no son verbo, pregunta, pronombre proclítico ni negación.
    pub contenido: Vec<Token>,
    pub args: Vec<Argumento>,
}

const VERBOS_CONSULTA: &[&str] = &[
    "ser", "decir", "dar", "saber", "ver", "mirar", "consultar", "tener", "quedar", "haber",
    "leer", "revisar", "comprobar", "mostrar", "estar", "indicar",
];

impl Frase {
    pub fn lema(&self) -> Option<&'static str> {
        self.verbo.as_ref().map(|v| v.lema)
    }

    /// ¿Alguna palabra de contenido está en la lista? (comparación exacta, sin tildes)
    pub fn tiene_nombre(&self, lista: &[&str]) -> bool {
        self.contenido.iter().any(|t| lista.contains(&t.n.as_str()))
    }

    /// ¿Aparece esta palabra en cualquier parte de la frase?
    pub fn tiene_token(&self, w: &str) -> bool {
        self.tokens.iter().any(|t| t.n == w)
    }

    /// Pregunta explícita, verbo de consulta, o frase corta sin verbo ("la hora").
    pub fn es_consulta(&self) -> bool {
        if self.pregunta.is_some() {
            return true;
        }
        match self.lema() {
            Some(l) => VERBOS_CONSULTA.contains(&l),
            None => self.tokens.len() <= 4,
        }
    }

    pub fn arg(&self, prep: &str) -> Option<&Argumento> {
        self.args.iter().find(|a| a.prep == prep)
    }

    pub fn tema(&self) -> &str {
        self.arg("").map(|a| a.texto.as_str()).unwrap_or("")
    }

    pub fn texto_libre(&self) -> String {
        self.contenido.iter().map(|t| t.o.as_str()).collect::<Vec<_>>().join(" ")
    }

    pub fn texto_completo(&self) -> String {
        self.tokens.iter().map(|t| t.o.as_str()).collect::<Vec<_>>().join(" ")
    }
}

// ---------------------------------------------------------------- normalización

pub fn normalizar(t: &str) -> String {
    t.chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'á' | 'à' | 'ä' => 'a',
            'é' | 'è' | 'ë' => 'e',
            'í' | 'ì' | 'ï' => 'i',
            'ó' | 'ò' | 'ö' => 'o',
            'ú' | 'ù' | 'ü' => 'u',
            c => c,
        })
        .collect()
}

fn tokenizar(texto: &str) -> Vec<Token> {
    let limpio: String = texto
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    limpio
        .split_whitespace()
        .map(|w| {
            let o = w.to_lowercase();
            let n = normalizar(&o);
            Token { o, n }
        })
        .collect()
}

// ---------------------------------------------------------------- cortesía

/// Muletillas y fórmulas de cortesía que se quitan del principio.
const PREFIJOS: &[&str] = &[
    "por favor", "porfa", "porfavor", "oye", "oiga", "hey", "eve", "eva", "ebe", "ibi", "ev",
    "vale", "venga", "bueno", "pues", "a ver si", "a ver", "disculpa", "perdona", "perdone", "ok",
    "okey", "si puedes", "si eres tan amable",
    "me puedes", "me podrias", "me puede", "me podria", "te importaria", "te importa",
    "serias tan amable de", "podrias", "puedes", "podria", "puede", "sabes",
    "me gustaria que", "quisiera que", "quiero que", "necesito que", "deseo que",
    "me gustaria", "quisiera", "necesito", "quiero", "deseo", "tengo que", "hay que",
];

const DESPEDIDAS: &[&[&str]] = &[&["por", "favor"], &["porfa"], &["porfavor"], &["gracias"]];

fn prefijos_ordenados() -> &'static Vec<Vec<&'static str>> {
    static P: OnceLock<Vec<Vec<&'static str>>> = OnceLock::new();
    P.get_or_init(|| {
        let mut v: Vec<Vec<&'static str>> =
            PREFIJOS.iter().map(|p| p.split_whitespace().collect()).collect();
        v.sort_by(|a, b| b.len().cmp(&a.len()));
        v
    })
}

fn limpiar_cortesia(mut t: Vec<Token>) -> Vec<Token> {
    loop {
        let mut quitado = false;
        for p in prefijos_ordenados() {
            if t.len() > p.len() && p.iter().zip(t.iter()).all(|(a, b)| *a == b.n) {
                t.drain(..p.len());
                quitado = true;
                break;
            }
        }
        if !quitado {
            break;
        }
    }
    loop {
        let mut quitado = false;
        for s in DESPEDIDAS {
            let k = s.len();
            if t.len() > k && t[t.len() - k..].iter().zip(s.iter()).all(|(b, a)| b.n == *a) {
                let nuevo = t.len() - k;
                t.truncate(nuevo);
                quitado = true;
                break;
            }
        }
        if !quitado {
            break;
        }
    }
    // "ponme por favor algo de queen": la cortesía en medio también sobra
    let mut i = 0;
    while i < t.len() {
        let par = t.len() > 2 && i + 1 < t.len() && t[i].n == "por" && t[i + 1].n == "favor";
        let sola = t.len() > 1 && (t[i].n == "porfa" || t[i].n == "porfavor");
        if par {
            t.drain(i..i + 2);
        } else if sola {
            t.remove(i);
        } else {
            i += 1;
        }
    }
    t
}

// ---------------------------------------------------------------- léxico verbal

struct V {
    lema: &'static str,
    regular: bool,
    formas: &'static [&'static str],
}

const fn v(lema: &'static str, regular: bool, formas: &'static [&'static str]) -> V {
    V { lema, regular, formas }
}

/// Verbos que EV conoce. Los regulares se conjugan solos; los irregulares
/// llevan sus formas escritas (sin tildes). Para enseñarle un verbo nuevo
/// basta con añadir una línea aquí.
const VERBOS: &[V] = &[
    v("poner", false, &["pon", "pone", "pones", "pongo", "ponga", "pongas", "pongan", "poned", "poniendo", "poner", "ponen"]),
    v("reproducir", false, &["reproduce", "reproduces", "reproduzco", "reproduzca", "reproduzcas", "reproduzcan", "reproducen", "reproducid", "reproduciendo"]),
    v("escuchar", true, &[]),
    v("tocar", true, &[]),
    v("llamar", true, &[]),
    v("telefonear", true, &[]),
    v("buscar", true, &[]),
    v("investigar", true, &[]),
    v("averiguar", true, &[]),
    v("consultar", true, &[]),
    v("decir", false, &["di", "dice", "dices", "digo", "diga", "digas", "digan", "decid", "diciendo", "dicen"]),
    v("dar", false, &["da", "das", "doy", "dad", "dando", "dan", "den"]),
    v("saber", false, &["sabe", "sabes", "sepa", "sepas", "sepan", "sabiendo", "saben"]),
    v("ver", false, &["ve", "ves", "veo", "vea", "veas", "vean", "viendo", "ved"]),
    v("mirar", true, &[]),
    v("leer", false, &["lee", "lees", "leo", "lea", "leas", "lean", "leyendo", "leed", "leen"]),
    v("revisar", true, &[]),
    v("comprobar", false, &["comprueba", "compruebas", "compruebo", "compruebe", "compruebes", "comprueben", "comprobando", "comprobad"]),
    v("mostrar", false, &["muestra", "muestras", "muestro", "muestre", "muestres", "muestren", "mostrando", "mostrad"]),
    v("indicar", true, &[]),
    v("ser", false, &["es", "eres", "soy", "sea", "seas", "son", "siendo", "somos", "fue", "fueron", "era", "eran"]),
    v("estar", false, &["esta", "estas", "estoy", "esten", "estamos", "estan", "estando"]),
    v("tener", false, &["tengo", "tienes", "tiene", "tenga", "tengas", "tengan", "tienen", "teniendo", "ten", "tenemos"]),
    v("haber", false, &["hay", "habiendo"]),
    v("quedar", true, &[]),
    v("hacer", false, &["hace", "haces", "hago", "haga", "hagas", "hagan", "haciendo", "haz", "hacen"]),
    v("activar", true, &[]),
    v("desactivar", true, &[]),
    v("apagar", true, &[]),
    v("encender", false, &["enciende", "enciendes", "enciendo", "encienda", "enciendas", "enciendan", "encendiendo", "encended", "encienden"]),
    v("cerrar", false, &["cierra", "cierras", "cierro", "cierre", "cierres", "cierren", "cierran", "cerrando", "cerrad"]),
    v("detener", false, &["deten", "detiene", "detienes", "detengo", "detenga", "detengas", "detengan", "detienen", "deteniendo", "detened"]),
    v("parar", true, &[]),
    v("callar", true, &[]),
    v("silenciar", true, &[]),
    v("quitar", true, &[]),
    v("dejar", true, &[]),
    v("avisar", true, &[]),
    v("notificar", true, &[]),
    v("ayudar", true, &[]),
];

fn formas_regulares(lema: &str) -> Vec<String> {
    let n = lema.len();
    let (raiz, fin) = lema.split_at(n - 2);
    let mut out = vec![lema.to_string()];

    let comunes: &[&str] = match fin {
        "ar" => &["a", "as", "o", "an", "ando", "ad", "amos"],
        "er" => &["e", "es", "o", "en", "iendo", "ed", "emos", "a", "as", "an"],
        _ => &["e", "es", "o", "en", "iendo", "id", "imos", "a", "as", "an"],
    };
    for s in comunes {
        out.push(format!("{}{}", raiz, s));
    }

    if fin == "ar" {
        // subjuntivo / imperativo de usted, con cambio ortográfico
        let r = if let Some(base) = raiz.strip_suffix('c') {
            format!("{}qu", base)
        } else if raiz.ends_with('g') {
            format!("{}u", raiz)
        } else if let Some(base) = raiz.strip_suffix('z') {
            format!("{}c", base)
        } else {
            raiz.to_string()
        };
        for s in ["e", "es", "en"] {
            out.push(format!("{}{}", r, s));
        }
    }
    out
}

fn tabla_formas() -> &'static HashMap<String, &'static str> {
    static T: OnceLock<HashMap<String, &'static str>> = OnceLock::new();
    T.get_or_init(|| {
        let mut m: HashMap<String, &'static str> = HashMap::new();
        for e in VERBOS {
            m.entry(e.lema.to_string()).or_insert(e.lema);
            if e.regular {
                for f in formas_regulares(e.lema) {
                    m.entry(f).or_insert(e.lema);
                }
            }
            for f in e.formas {
                m.entry(f.to_string()).or_insert(e.lema);
            }
        }
        m
    })
}

const CLITICOS: &[&str] = &["me", "te", "se", "lo", "la", "le", "los", "las", "les", "nos"];

fn base_verbal(n: &str, prof: u8, cl: &mut Vec<&'static str>) -> Option<&'static str> {
    if let Some(l) = tabla_formas().get(n) {
        return Some(*l);
    }
    if prof == 0 {
        return None;
    }
    for c in CLITICOS {
        if n.len() > c.len() + 1 && n.ends_with(c) {
            let base = &n[..n.len() - c.len()];
            if let Some(l) = base_verbal(base, prof - 1, cl) {
                cl.push(*c);
                return Some(l);
            }
        }
    }
    None
}

/// Devuelve el infinitivo de una forma verbal y los pronombres pegados.
/// "ponmelo" -> ("poner", ["lo", "me"]); "apagate" -> ("apagar", ["te"]).
pub fn lematizar(n: &str) -> Option<(&'static str, Vec<&'static str>)> {
    let mut cl = Vec::new();
    base_verbal(n, 2, &mut cl).map(|l| (l, cl))
}

// ---------------------------------------------------------------- análisis

const INTERROGATIVOS: &[&str] = &[
    "que", "quien", "quienes", "cual", "cuales", "cuando", "donde", "adonde", "como", "cuanto",
    "cuanta", "cuantos", "cuantas",
];
const PROCLITICOS: &[&str] = &["me", "te", "se", "lo", "la", "le", "los", "las", "les", "nos"];
const PREPS_ARG: &[&str] = &["a", "al", "en", "para", "con", "desde", "hacia"];

fn detectar_pregunta(t: &[Token]) -> (Option<String>, Vec<usize>) {
    if let Some(f) = t.first() {
        if INTERROGATIVOS.contains(&f.n.as_str()) {
            return (Some(f.n.clone()), vec![0]);
        }
        if ["a", "de", "en", "por", "para", "desde"].contains(&f.n.as_str()) {
            if let Some(s) = t.get(1) {
                if INTERROGATIVOS.contains(&s.n.as_str()) {
                    return (Some(s.n.clone()), vec![0, 1]);
                }
            }
        }
    }
    (None, vec![])
}

fn buscar_verbo(t: &[Token]) -> Option<Verbo> {
    let mut ambiguo: Option<Verbo> = None;
    for (i, tok) in t.iter().enumerate() {
        // "para" casi siempre es preposición, salvo al principio ("para de escuchar")
        if tok.n == "para" && i > 0 {
            continue;
        }
        if let Some((lema, clitico)) = lematizar(&tok.n) {
            let verbo = Verbo { lema, pos: i, clitico };
            // "esta/estas" suelen ser demostrativos: solo cuentan si no hay otro verbo
            if tok.n == "esta" || tok.n == "estas" {
                if ambiguo.is_none() {
                    ambiguo = Some(verbo);
                }
                continue;
            }
            return Some(verbo);
        }
    }
    ambiguo
}

fn cerrar_chunk(args: &mut Vec<Argumento>, prep: &str, buf: &mut Vec<Token>) {
    if buf.is_empty() {
        return;
    }
    let texto = buf.iter().map(|t| t.o.as_str()).collect::<Vec<_>>().join(" ");
    let norm = buf.iter().map(|t| t.n.as_str()).collect::<Vec<_>>().join(" ");
    args.push(Argumento { prep: prep.to_string(), texto, norm });
    buf.clear();
}

pub fn analizar(texto: &str) -> Frase {
    let tokens = limpiar_cortesia(tokenizar(texto));
    let (pregunta, idx_pregunta) = detectar_pregunta(&tokens);
    let verbo = buscar_verbo(&tokens);

    let mut excluir = vec![false; tokens.len()];
    for i in &idx_pregunta {
        excluir[*i] = true;
    }

    let mut negada = false;
    let limite = verbo.as_ref().map(|v| v.pos).unwrap_or(tokens.len());
    for (i, t) in tokens.iter().enumerate().take(limite) {
        if t.n == "no" {
            negada = true;
            excluir[i] = true;
        }
    }
    if let Some(vb) = &verbo {
        excluir[vb.pos] = true;
        // pronombres justo antes del verbo: "me la pones"
        let mut j = vb.pos;
        let mut n = 0;
        while j > 0 && n < 2 && PROCLITICOS.contains(&tokens[j - 1].n.as_str()) {
            excluir[j - 1] = true;
            j -= 1;
            n += 1;
        }
    }

    let contenido: Vec<Token> = tokens
        .iter()
        .enumerate()
        .filter(|(i, _)| !excluir[*i])
        .map(|(_, t)| t.clone())
        .collect();

    // Reparto en complementos según la preposición que los introduce
    let mut args: Vec<Argumento> = Vec::new();
    let mut prep = String::new();
    let mut buf: Vec<Token> = Vec::new();
    for t in &contenido {
        if PREPS_ARG.contains(&t.n.as_str()) {
            cerrar_chunk(&mut args, &prep, &mut buf);
            prep = if t.n == "al" { "a".to_string() } else { t.n.clone() };
        } else {
            buf.push(t.clone());
        }
    }
    cerrar_chunk(&mut args, &prep, &mut buf);

    Frase { original: texto.to_string(), tokens, pregunta, verbo, negada, contenido, args }
}
