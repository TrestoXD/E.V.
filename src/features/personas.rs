//! Lo que EV sabe de tu gente (antes vivía en data.rs).
//! Si EV no encuentra a la persona aquí, la busca en internet.

use crate::features::nlu::normalizar;

const YANG: &str = "yang es su mejor amigo jefe, desea conocer más información de él?";
const ALBA: &str = "alba es el Amor de su vida señor, la razón de su esfuerzo, se encuentra bien? o simplemente necesita más información sobre ella?";

/// Busca por nombre o apodo (sin distinguir mayúsculas ni tildes).
pub fn buscar(nombre: &str) -> Option<&'static str> {
    match normalizar(nombre.trim()).as_str() {
        "yang" | "jiayang" => Some(YANG),
        "alba" | "rene" | "mi amor" | "mj" => Some(ALBA),
        _ => None,
    }
}
