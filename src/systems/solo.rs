//! A sniper on his own (js jobs.js `setJob`:38 and squads.js `moveUnits`:966-992 @35266ce): a man who takes the
//! sniper's Job in a squad of more than `sniper_team` men leaves it for a new squad of his own at the end of the list,
//! "a free hunter" the radio says, whom a scout may later join.
//!
//! The HUD's Job choice asks for it ([`GoSolo`]); [`send_solo`] moves him out: out of the building he holds, out of
//! his squad's list (the men after him one place lower, in the buildings' rolls too), into a squad of one, which holds
//! where he stands. In a campaign the sector's carry is kept right ([`crate::campaign::squads::SquadLink::left`]): the
//! man he was is no longer carried in his old squad, and his new squad goes out at the sector's end as a squad that
//! came with no carry, his Job, level and experience as the field left them.

use bevy::prelude::*;

use super::{
    combat::Battle,
    garrison::{self, Buildings},
    infantry::{Aboard, Infantry, Side, Squad},
};
use crate::{
    config::GameConfig,
    presentation::sound::{Sfx, SfxKind},
};

/// The men to send off on their own: squad and man (the HUD's Job choice fills it).
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct GoSolo(pub Vec<(usize, usize)>);

/// Man `j` of squad `s` out of it into a new squad of his own at the end of the list (js `moveUnits([m], null)`):
/// he comes out of the building he holds, the buildings' rolls are moved one place down for the men after him, and
/// his new squad, "Squadra N", holds where he stands. `None` when he is no man of ours on his feet (one aboard stays,
/// as in the JS).
pub fn go_solo(inf: &mut Infantry, bl: Option<&mut Buildings>, cfg: &GameConfig, (s, j): (usize, usize)) -> Option<usize> {
    let q = inf.squads.get(s)?;
    let m = q.soldiers.get(j)?;
    if q.side != Side::Player || q.ward || !m.alive() || m.aboard != Aboard::Foot || q.soldiers.len() < 2 {
        return None;
    }
    match bl {
        Some(bl) => {
            if m.held.is_some() {
                garrison::exit(inf, bl, &cfg.pathing, &cfg.infantry, (s, j), 0);
            }
            bl.shift_out(s, j);
        }
        None => inf.squads[s].soldiers[j].held = None,
    }
    let mut m = inf.squads[s].soldiers.remove(j);
    m.path.clear();
    m.dest = None;
    m.to_bld = None;
    let n = inf.squads.iter().filter(|q| q.side == Side::Player && !q.ward).count() + 1;
    let mut q = Squad::new(Side::Player, vec![m]);
    q.name = format!("Squadra {n}");
    inf.squads.push(q);
    Some(inf.squads.len() - 1)
}

/// Sends off the men asked for ([`GoSolo`]): each into a squad of his own, the radio saying so (js `say`, `sfx('radio')`),
/// the campaign's carry kept right.
#[allow(clippy::too_many_arguments)]
pub fn send_solo(
    mut asked: ResMut<GoSolo>,
    cfg: Res<GameConfig>,
    inf: Option<ResMut<Infantry>>,
    mut bl: Option<ResMut<Buildings>>,
    mut link: Option<ResMut<crate::campaign::squads::SquadLink>>,
    mut battle: Option<ResMut<Battle>>,
    mut sfx: Option<ResMut<Messages<Sfx>>>,
) {
    if asked.0.is_empty() {
        return;
    }
    let Some(mut inf) = inf else {
        asked.0.clear();
        return;
    };
    let mut todo = std::mem::take(&mut asked.0);
    while !todo.is_empty() {
        let (s, j) = todo.remove(0);
        let Some(to) = go_solo(&mut inf, bl.as_deref_mut(), &cfg, (s, j)) else { continue };
        // the men after him in his old squad are one place lower: so are the asks still to do
        for t in todo.iter_mut().filter(|t| t.0 == s && t.1 > j) {
            t.1 -= 1;
        }
        if let Some(l) = link.as_deref_mut() {
            l.left(s, j);
        }
        let name = inf.squads[to].name.clone();
        if let Some(b) = battle.as_deref_mut() {
            b.say(&name, &format!("{name}: 1 soldato."));
            b.say(&name, "Il cecchino ora è un battitore libero: affiancagli un esploratore.");
        }
        if let Some(o) = sfx.as_deref_mut() {
            o.write(Sfx::ui(SfxKind::Radio));
        }
    }
}

/// The automatic look (`RUSTLINE_AUTO_SOLO` set to a folder): 3 s into the fight, the first man of our first squad
/// of more than `sniper_team` who is no sniper takes the sniper's role and is asked off on his own, as the HUD's Job
/// choice does; a second later `porting-campagna-cecchino-solo.png` in that folder (the squads' cards and the radio).
pub fn auto_solo(
    mut commands: Commands,
    real: Res<Time<Real>>,
    cfg: Res<GameConfig>,
    jobs: Option<Res<super::jobs::Jobs>>,
    inf: Option<ResMut<Infantry>>,
    mut asked: ResMut<GoSolo>,
    mut st: Local<(u8, f32)>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(dir) = std::env::var_os("RUSTLINE_AUTO_SOLO").map(std::path::PathBuf::from) else { return };
    let (Some(mut inf), Some(jobs)) = (inf, jobs) else { return };
    let now = real.elapsed_secs();
    match st.0 {
        0 if now > 3.0 => {
            let Some(r) = cfg.role.iter().position(|d| d.id == "sniper") else {
                eprintln!("rustline cecchino: nessun ruolo sniper tra i [[role]]");
                st.0 = 9;
                return;
            };
            let team = jobs.trade.sniper_team;
            let at = inf.squads.iter().enumerate().find_map(|(s, q)| {
                (q.side == Side::Player && !q.ward && q.soldiers.iter().filter(|m| m.alive()).count() > team).then(|| q.soldiers.iter().position(|m| m.alive() && m.role != r).map(|j| (s, j))).flatten()
            });
            let Some((s, j)) = at else {
                eprintln!("rustline cecchino: nessuna squadra di più di {team} uomini");
                st.0 = 9;
                return;
            };
            inf.squads[s].soldiers[j].role = r;
            asked.0.push((s, j));
            println!("rustline cecchino: l'uomo {j} della {} diventa cecchino e lascia la squadra", inf.squads[s].name);
            *st = (1, now);
        }
        1 if now - st.1 > 1.0 => {
            let cards: Vec<String> = inf.squads.iter().filter(|q| q.side == Side::Player && !q.ward).map(|q| format!("{} ({})", q.name, q.soldiers.len())).collect();
            let _ = std::fs::create_dir_all(&dir);
            let path = dir.join("porting-campagna-cecchino-solo.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
            println!("rustline cecchino: squadre {}; screenshot {}", cards.join(", "), path.display());
            st.0 = 9;
        }
        _ => {}
    }
}

/// Registers [`GoSolo`], [`send_solo`] and the automatic look.
pub struct SoloPlugin;

impl Plugin for SoloPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GoSolo>().add_systems(Update, (auto_solo, send_solo).chain());
    }
}
