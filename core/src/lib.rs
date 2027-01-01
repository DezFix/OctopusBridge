//! Ядро «Феникса»: движки, файл перевода, машинный перевод, мост с игрой.
//! Здесь нет интерфейса, всё проверяется тестами без настоящих игр.

pub mod asar;
pub mod assets;
pub mod bridge;
pub mod check;
pub mod copies;
pub mod detect;
pub mod doctor;
pub mod dxa;
pub mod files;
pub mod font;
pub mod godot;
pub mod gres;
pub mod guard;
pub mod kirikiri;
pub mod lang;
pub mod launch;
pub mod locale;
pub mod marshal;
pub mod mask;
pub mod memory;
pub mod ink;
pub mod ocr;
pub mod pack;
pub mod packed;
pub mod pck;
pub mod project;
pub mod renpy;
pub mod rgss;
pub mod qsp;
pub mod rm2k;
pub mod rpa;
pub mod rpgm;
pub mod saves;
pub mod share;
mod smaz;
pub mod terms;
pub mod tongues;
pub mod translate;
pub mod twine;
pub mod tyrano;
pub mod unity;
pub mod unreal;
pub mod update;
pub mod video;
pub mod virus;
pub mod wolf;
pub mod words;
pub mod world;
pub mod zip;

pub type Res<T> = Result<T, String>;

/// Строка, найденная в игре: оригинал и место, понятное человеку.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub src: String,
    pub place: String,
    /// Похоже на служебный ключ: показываем, но сами не переводим.
    pub skip: bool,
    /// Кто говорит. От этого зависят род и обращение в переводе.
    pub who: String,
}

impl Found {
    /// Служебная ли строка.
    pub fn skip(self, skip: bool) -> Self {
        Found { skip, ..self }
    }

    pub fn by(self, who: impl Into<String>) -> Self {
        Found { who: who.into(), ..self }
    }

    pub fn new(src: impl Into<String>, place: impl Into<String>) -> Self {
        Found { src: src.into(), place: place.into(), skip: false, who: String::new() }
    }
}

/// Языки, которые в игру вложил сам автор. Пустой код: язык, на котором она написана.
pub fn langs(game: &detect::Game) -> Vec<lang::Own> {
    match game.engine {
        detect::Engine::Renpy => renpy::langs(game),
        // Файлы языков подменяются при загрузке, а в архив наш скрипт попадает уже после неё
        detect::Engine::Rpgm if packed::find(&game.root, &game.start).is_some() => vec![],
        detect::Engine::Rpgm => lang::list(&rpgm::base(&game.root)),
        detect::Engine::Godot => godot::langs(game),
        detect::Engine::Unreal => unreal::langs(game),
        _ => vec![],
    }
}

/// Языки, которые автор хранит в своих файлах, мимо движка. Пусто: таких нет.
pub fn tongues(game: &detect::Game) -> tongues::Tongues {
    match game.engine {
        detect::Engine::Godot => godot::open(game).map(|p| godot::tongues(&p)).unwrap_or_default(),
        _ => Default::default(),
    }
}

/// Сколько файлов, где может быть текст, программа не смогла прочитать.
pub fn gaps(game: &detect::Game) -> usize {
    match game.engine {
        detect::Engine::Renpy => renpy::gaps(game),
        detect::Engine::Rpgm => packed::unpack(game).map_or(1, |_| rpgm::gaps(game)),
        detect::Engine::Godot => godot::gaps(game),
        detect::Engine::Unreal => unreal::gaps(game),
        _ => 0,
    }
}

/// Найти весь переводимый текст игры. `from`: код языка автора из `langs`.
pub fn extract(game: &detect::Game, from: Option<&str>) -> Res<Vec<Found>> {
    let mut list = match game.engine {
        detect::Engine::Renpy => renpy::extract(game, from),
        detect::Engine::Rpgm => packed::unpack(game).and_then(|_| rpgm::extract(game, from)),
        detect::Engine::Godot => godot::extract(game, from),
        detect::Engine::Twine => twine::extract(game),
        detect::Engine::Qsp => qsp::extract(game),
        detect::Engine::Tyrano => tyrano::extract(game),
        detect::Engine::Wolf => wolf::extract(game),
        detect::Engine::Rgss => rgss::extract(game),
        detect::Engine::Unity => unity::extract(game),
        detect::Engine::Rm2k => rm2k::extract(game),
        detect::Engine::Kirikiri => kirikiri::extract(game),
        detect::Engine::Unreal => unreal::extract(game, from),
    }?;
    // Имя часто стоит прямо в реплике, движок о нём не знает
    for f in list.iter_mut().filter(|f| f.who.is_empty()) {
        f.who = mask::who(game.engine.key(), &f.src).unwrap_or_default();
    }
    Ok(list)
}
