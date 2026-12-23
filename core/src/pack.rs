//! Архивы с файлами игры, общий вид для всех движков.

use crate::{asar::Asar, dxa::Dxa, rgss::Rgssad, rpa::Rpa, zip::Zip, Res};

pub enum Pack {
    Rpa(Rpa),
    Asar(Asar),
    Zip(Zip),
    Rgss(Rgssad),
    Dxa(Dxa),
}

impl Pack {
    /// Имена файлов и их размеры.
    pub fn list(&self) -> Vec<(String, u64)> {
        match self {
            Pack::Rpa(p) => p.index.iter().map(|(n, e)| (n.clone(), e.1)).collect(),
            Pack::Asar(p) => p.index.iter().map(|(n, e)| (n.clone(), e.1)).collect(),
            Pack::Zip(p) => p.index.iter().map(|(n, e)| (n.clone(), e.size)).collect(),
            Pack::Rgss(p) => p.index.iter().map(|(n, e)| (n.clone(), e.size as u64)).collect(),
            Pack::Dxa(p) => p.index.iter().map(|(n, e)| (n.clone(), e.size)).collect(),
        }
    }

    pub fn read(&self, name: &str) -> Res<Vec<u8>> {
        match self {
            Pack::Rpa(p) => p.read(name),
            Pack::Asar(p) => p.read(name),
            Pack::Zip(p) => p.read(name),
            Pack::Rgss(p) => p.read(name),
            Pack::Dxa(p) => p.read(name),
        }
    }
}
