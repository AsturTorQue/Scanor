//! Idiomas de la interfaz. El texto original está en español; la tabla de
//! `i18n_table.rs` da la traducción a cada idioma. Si falta una traducción,
//! se muestra el texto en español.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

/// (código, nombre visible) en el mismo orden que las columnas de la tabla.
pub const LANGS: [(&str, &str); 4] = [("es", "Español"), ("en", "English"), ("pt", "Português"), ("fr", "Français")];

static LANG: AtomicUsize = AtomicUsize::new(0);

include!("i18n_table.rs");

fn table() -> &'static HashMap<&'static str, [&'static str; 3]> {
    static T: OnceLock<HashMap<&'static str, [&'static str; 3]>> = OnceLock::new();
    T.get_or_init(|| TABLE.iter().map(|(es, en, pt, fr)| (*es, [*en, *pt, *fr])).collect())
}

pub fn set_lang(code: &str) {
    let i = LANGS.iter().position(|(c, _)| *c == code).unwrap_or(0);
    LANG.store(i, Ordering::Relaxed);
}

pub fn lang() -> &'static str {
    LANGS[LANG.load(Ordering::Relaxed).min(LANGS.len() - 1)].0
}

/// Traduce un texto fijo de la interfaz.
pub fn tr(s: &'static str) -> &'static str {
    let l = LANG.load(Ordering::Relaxed);
    if l == 0 {
        return s;
    }
    match table().get(s) {
        Some(t) if !t[l - 1].is_empty() => t[l - 1],
        _ => s,
    }
}

/// Traduce un texto que llega como dato (estado de impresora, tipo de historial…).
pub fn tr_dyn(s: &str) -> String {
    let l = LANG.load(Ordering::Relaxed);
    if l == 0 {
        return s.to_string();
    }
    match table().get(s) {
        Some(t) if !t[l - 1].is_empty() => t[l - 1].to_string(),
        _ => s.to_string(),
    }
}

/// Sustituye cada `{…}` del texto (ya traducido) por el siguiente valor.
pub fn fill(template: &str, args: &[String]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut it = args.iter();
    let mut chars = template.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                out.push('{');
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                out.push('}');
            }
            '{' => {
                for d in chars.by_ref() {
                    if d == '}' {
                        break;
                    }
                }
                if let Some(a) = it.next() {
                    out.push_str(a);
                }
            }
            _ => out.push(c),
        }
    }
    out
}

/// Como `format!`, pero traduciendo el texto. Cada `{…}` del texto recibe el
/// siguiente argumento ya formateado.
#[macro_export]
macro_rules! tf {
    ($t:literal $(, $a:expr)* $(,)?) => {
        $crate::i18n::fill($crate::i18n::tr($t), &[$( ($a).to_string() ),*])
    };
}
