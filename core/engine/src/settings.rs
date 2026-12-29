//! The settings on a shelf of their own: the window reads them before it has a downloader.

use crate::data::{put_choice, put_text};
use odd_border::{Answer, Ask, Call, Kind, Result, Shelf, Trouble};
use odd_settings::{Preset, Settings, preset};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

static OPEN: Shelf<Arc<Kept>> = Shelf::new();

pub struct Kept {
    pub settings: Settings,
    /// Goes up with every change, whoever makes it. So the window knows which ones it has seen.
    turn: Arc<AtomicI64>,
}

impl Kept {
    /// The number first: when somebody changes them right now, the window looks once too often and not once too little.
    fn now(&self) -> Answer {
        let turn = self.turn.load(Ordering::Acquire);
        Answer::new().number(turn).text(&self.settings.to_json())
    }
}

pub fn get(ask: &mut Ask) -> Result<Arc<Kept>> {
    Ok(Arc::clone(&*OPEN.get(ask.number()?)?))
}

pub fn settings_open(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let settings = Settings::load(&ask.path()?);
    let turn = Arc::new(AtomicI64::new(0));
    let counter = turn.clone();
    settings.on_changed(move || _ = counter.fetch_add(1, Ordering::AcqRel));
    let is_new = settings.is_new_here();
    Ok(Answer::new().number(OPEN.put(Arc::new(Kept { settings, turn }))).yes(is_new))
}

pub fn settings_close(ask: &mut Ask, _: &Call) -> Result<Answer> {
    OPEN.remove(ask.number()?);
    Ok(Answer::new())
}

pub fn settings_now(ask: &mut Ask, _: &Call) -> Result<Answer> {
    Ok(get(ask)?.now())
}

/// Takes only what is different, and gives back what became of it.
pub fn settings_change(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let kept = get(ask)?;
    kept.settings.change_json(ask.text()?).map_err(|wrong| Trouble::new(Kind::Damaged, wrong.0))?;
    Ok(kept.now())
}

pub fn settings_choice(ask: &mut Ask, _: &Call) -> Result<Answer> {
    Ok(put_choice(Answer::new(), &get(ask)?.settings.get().to_choice()))
}

/// Saves, removes or uses one.
pub fn settings_preset(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let kept = get(ask)?;
    let what = match ask.number()? {
        0 => preset::SAVE,
        1 => preset::REMOVE,
        _ => preset::USE,
    };
    preset::act(&kept.settings, what, ask.text()?);
    Ok(kept.now())
}

/// The one that has exactly the choices of now.
pub fn settings_current_preset(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let now = get(ask)?.settings.get();
    let current = now.presets.iter().find(|one| **one == Preset::of(&now, &one.name));
    Ok(put_text(Answer::new(), current.map(|one| &*one.name)))
}
