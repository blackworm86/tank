//! The field workshop (porting phase 5, sub-phase d): js/systems/workshop.js at commit 35266ce. It opens at the
//! sector's exit, before the campaign's map (js/campaign.js `leaveSector`; interface.rs `LeaveAsk`), so what is bought
//! here is what the run carries out: the "Mezzo" tab is the tank screen live (it buys and mounts), the "Caserma" tab
//! shows the squads, the "Riparazioni" tab brings the integrity back. The "Caserma" tab shows the squads: each man's Job, level and
//! experience (js/systems/barracks.js `registerShopTab('barracks')`). The port buys men and vehicles in the campaign's
//! barracks on the region map (C, between sectors, `crate::campaign::field`): the carry is what crosses into the next
//! sector, so the tab in the field sends the player there.

use bevy::prelude::*;

use super::{
    hud::{gear_icon, rank_pips, unit_icon},
    interface::{Screen, UiState},
    paint::{Align, ButtonOpts, Paint, hc, hex, rgba},
    tankscreen::{PanelRes, draw_tank_panel, with_panel},
};
use crate::{
    config::GameConfig,
    content::data::Content,
    systems::{
        combat::Battle,
        gunnery::Gun,
        infantry::{Infantry, Side},
        jobs::Jobs,
        loadout::{self, Catalog, Loadout},
    },
};

/// The tabs' names (keys 1, 2 and 3).
pub const TABS: [&str; 3] = ["Mezzo", "Caserma", "Riparazioni"];

/// This garage's stock: the first two advanced systems in the catalogue the player does not own (the JS draws them
/// at random per garage; with one field workshop the port keeps them fixed until the campaign brings garages).
pub fn garage_stock(cat: &Catalog, lo: &Loadout) -> Vec<String> {
    cat.systems.iter().map(|s| s.id.clone()).filter(|id| !lo.owned.contains(id)).take(2).collect()
}

/// The barracks tab's men, their Jobs' rules, the campaign (where the men are bought).
type BarracksRes<'w> = (Option<Res<'w, Infantry>>, Option<Res<'w, Jobs>>, Option<Res<'w, crate::campaign::CampaignRun>>);

/// The workshop's screen (`drawShop`).
#[allow(clippy::too_many_arguments)]
pub fn draw_workshop(
    mut paint: ResMut<Paint>,
    screen: Res<Screen>,
    cfg: Res<GameConfig>,
    content: Option<Res<Content>>,
    mut ui: ResMut<UiState>,
    res: PanelRes,
    mut battle: Option<ResMut<Battle>>,
    (inf, jobs, run): BarracksRes,
    mut guns: Query<&mut Gun>,
) -> Result<(), String> {
    let campaign = run.is_some();
    if *screen != Screen::Workshop {
        return Ok(());
    }
    let Ok(mut gun) = guns.single_mut() else { return Ok(()) };
    let (w, h) = (paint.w, paint.h);
    let p = &mut *paint;
    p.fill_rect(0.0, 0.0, w, h, rgba(14, 10, 8, 0.8));
    let (x0, y0, pw, ph) = (30.0, 24.0, w - 60.0, h - 48.0);
    p.panel(x0, y0, pw, ph);
    let title = if ui.sandbox { "Officina di prova - tutto gratis" } else { "Officina da campo - prima di partire" };
    p.text(title, x0 + 24.0, y0 + 30.0, 24.0, hex("#ffd9a0"), Align::Left);
    let sc = res.3.as_ref().map_or(0, |s| s.0);
    gear_icon(p, x0 + pw - 200.0, y0 + 30.0, 10.0, hc::GOLD);
    p.text(if ui.sandbox { "gratis".to_string() } else { format!("{sc} rottami") }, x0 + pw - 184.0, y0 + 30.0, 18.0, hc::GOLD, Align::Left);
    // The tabs.
    for (i, t) in TABS.iter().enumerate() {
        let bx = x0 + 24.0 + i as f32 * 170.0;
        if p.button(bx, y0 + 50.0, 160.0, 28.0, &format!("{}  {t}", i + 1), ButtonOpts::size(15.0).active(ui.tab == i)) {
            ui.tab = i;
            ui.pick = None;
        }
    }
    let top = y0 + 92.0;
    let bottom = y0 + ph - 44.0;
    if ui.tab == 0 {
        let stock = match (res.0.as_ref(), res.1.as_ref()) {
            (Some(c), Some(l)) => garage_stock(c, l),
            _ => Vec::new(),
        };
        with_panel(p, &cfg, content.as_deref(), &mut ui, res, battle.as_deref(), &mut gun, true, stock, |p, c| draw_tank_panel(p, c, x0, pw, top, bottom))?;
    } else if ui.tab == 1 {
        draw_barracks(p, &cfg, inf.as_deref(), jobs.as_deref(), campaign, x0 + 24.0, top, pw - 48.0);
    } else {
        let (Some(cat), Some(mut scrap)) = (res.0, res.3) else { return Err(crate::hud_err!("il carico del carro non è pronto")) };
        let Some(b) = battle.as_mut() else { return Err(crate::hud_err!("la battaglia non è pronta")) };
        let max = b.tank_max;
        draw_repairs(p, &cat, &mut b.tank_hp, max, &mut scrap.0, &mut ui, x0 + 24.0, top, pw - 48.0);
    }
    if !ui.msg.is_empty() {
        p.text(ui.msg.clone(), x0 + pw / 2.0, y0 + ph - 34.0, 14.0, hex("#ffe08a"), Align::Center);
    }
    let keys = if ui.sandbox {
        "K o Esc: torna al campo   ·   1-3: schede   ·   tutto gratis, i livelli scendono con −   ·   F8 in campo: scafo"
    } else if ui.leaving { "Invio o Esc: parti per la mappa della campagna   ·   Backspace: resta nel settore   ·   1-3: schede" } else { "Esc: torna al campo   ·   1-3: schede   ·   il gioco è in pausa" };
    p.text(keys, x0 + pw / 2.0, y0 + ph - 14.0, 13.0, hc::DIM, Align::Center);
    Ok(())
}

/// Each frame: scrap spent in the workshop (a system bought or mounted, shells, repairs) rings the coin (js loadout.js:50,
/// :108, :131, :154, workshop repairs `sfx('coin')`). The campaign's barracks ring their own (`campaign::field`).
pub fn workshop_coin(screen: Res<Screen>, scrap: Option<Res<crate::campaign::economy::Scrap>>, out: Option<ResMut<Messages<super::sound::Sfx>>>, mut last: Local<Option<i32>>) {
    let now = scrap.map(|s| s.0);
    if *screen == Screen::Workshop
        && let (Some(was), Some(now), Some(mut out)) = (*last, now, out)
        && now < was
    {
        out.write(super::sound::Sfx::ui(super::sound::SfxKind::Coin));
    }
    *last = now;
}

/// The "Caserma" tab (`registerShopTab('barracks')`): our squads, each man with his Job's icon, his level's ticks, his
/// experience toward the next level and his line under the mouse; then where the men are bought.
#[allow(clippy::too_many_arguments)]
fn draw_barracks(p: &mut Paint, cfg: &GameConfig, inf: Option<&Infantry>, jobs: Option<&Jobs>, campaign: bool, x: f32, y: f32, w: f32) {
    p.text("Le tue squadre", x, y + 6.0, 17.0, hex("#ffd9a0"), Align::Left);
    let mut tip: Option<(String, f32, f32)> = None;
    let ours: Vec<&crate::systems::infantry::Squad> = inf.map_or(Vec::new(), |i| i.squads.iter().filter(|q| q.side == Side::Player).collect());
    for (i, sq) in ours.iter().enumerate() {
        let yy = y + 24.0 + i as f32 * 56.0;
        p.rrect(x, yy, 480.0, 50.0, 5.0, Some(rgba(0, 0, 0, 0.3)), Some(hex("#5a4030")));
        p.text(format!("{}. {}", i + 1, sq.name), x + 12.0, yy + 15.0, 15.0, hc::TEXT, Align::Left);
        for (j, m) in sq.soldiers.iter().enumerate() {
            let (ix, iy) = (x + 20.0 + j as f32 * 24.0, yy + 36.0);
            let role = cfg.role.get(m.role);
            let kind = role.map_or("rifle", |r| r.id.as_str());
            unit_icon(p, kind, ix, iy, 18.0, if m.alive() { hex("#a8d870") } else { hex("#5a3a32") }, hex("#5a4030"), !m.alive());
            if !m.alive() {
                continue;
            }
            rank_pips(p, ix, iy - 10.5, if kind == "recruit" { 0 } else { m.job.rank.min(3) }, 0.85);
            if let Some((f, ready, line)) = jobs.and_then(|jb| jb.rules.progress(kind, role.map_or("", |r| r.name.as_str()), &m.job)) {
                p.fill_rect(ix - 8.0, iy + 11.0, 16.0, 2.0, rgba(0, 0, 0, 0.5));
                p.fill_rect(ix - 8.0, iy + 11.0, 16.0 * f, 2.0, if ready { hex("#ffd36a") } else { hex("#e0b860") });
                if p.hover(ix - 10.0, iy - 10.0, 20.0, 22.0) {
                    tip = Some((line, ix, iy));
                }
            }
        }
        let alive = sq.soldiers.iter().filter(|m| m.alive()).count();
        let fallen = sq.soldiers.len() - alive;
        let (s, col) = if fallen > 0 { (format!("{fallen} caduti"), hc::WARN) } else { ("Al completo".to_owned(), hc::OK) };
        p.text(s, x + 470.0, yy + 25.0, 14.0, col, Align::Right);
    }
    if ours.is_empty() {
        p.text("Nessuna squadra.", x, y + 40.0, 15.0, hc::DIM, Align::Left);
    }
    // where the men are bought: the campaign's barracks between sectors
    let rx = x + 516.0;
    p.text("Rinforzi, reclute e mezzi", rx, y + 6.0, 17.0, hex("#ffd9a0"), Align::Left);
    let line = if campaign {
        "Si comprano nella caserma della campagna, sulla mappa della regione (tasto C), tra un settore e l'altro: lì si rimpiazzano i caduti, si arruolano le reclute e si assegnano jeep e Half Track."
    } else {
        "Rinforzi e reclute si comprano solo in campagna, nella caserma sulla mappa della regione (tasto C)."
    };
    let wrap_w = (w - 516.0).clamp(200.0, 456.0);
    let mut ly = y + 30.0;
    for l in Paint::wrap(line, wrap_w, 13.0) {
        p.text(l, rx, ly, 13.0, hc::DIM, Align::Left);
        ly += 17.0;
    }
    ly += 10.0;
    let jobs_line = "Tutti partono da Recluta: con l'esperienza ognuno sceglie il suo incarico dalla scheda della squadra (Fuciliere, Esploratore, Medico, Geniere, poi le specializzazioni).";
    for l in Paint::wrap(jobs_line, wrap_w, 13.0) {
        p.text(l, rx, ly, 13.0, hc::DIM, Align::Left);
        ly += 17.0;
    }
    if let Some((line, ix, iy)) = tip {
        let tw = Paint::measure(&line, 12.0, false) + 20.0;
        p.rrect(ix + 14.0, iy - 12.0, tw, 24.0, 5.0, Some(rgba(24, 18, 14, 0.94)), Some(hex("#8a7050")));
        p.text(line, ix + 24.0, iy, 12.0, hc::TEXT, Align::Left);
    }
}

/// The "Riparazioni" tab: the integrity bar and the two buttons (`drawRepairs`).
#[allow(clippy::too_many_arguments)]
fn draw_repairs(p: &mut Paint, cat: &Catalog, hp: &mut f32, max: f32, scrap: &mut i32, ui: &mut UiState, x: f32, y: f32, w: f32) {
    p.text("Integrità del carro", x, y + 10.0, 16.0, hex("#ffd9a0"), Align::Left);
    let frac = if max > 0.0 { *hp / max } else { 0.0 };
    let col = if frac > 0.6 { hc::OK } else if frac > 0.3 { hc::WARN } else { hc::BAD };
    p.bar(x, y + 24.0, w.min(520.0), 16.0, frac, col, None);
    p.text(format!("{:.0} / {:.0}", hp.max(0.0), max), x + w.min(520.0) + 12.0, y + 32.0, 15.0, hc::TEXT, Align::Left);
    let miss = (max - *hp).ceil().max(0.0);
    let free = ui.sandbox;
    let c50 = loadout::repair_cost(cat, miss.min(50.0));
    let call = loadout::repair_cost(cat, miss);
    let mut act = None;
    let label = |n: &str, c: i32| if free { format!("{n} (gratis)") } else { format!("{n} ({c})") };
    if p.button(x, y + 56.0, 220.0, 30.0, &label("Ripara 50", c50), ButtonOpts::size(14.0).off(miss <= 0.0)) {
        act = Some(false);
    }
    if p.button(x + 232.0, y + 56.0, 220.0, 30.0, &label("Ripara tutto", call), ButtonOpts::size(14.0).off(miss <= 0.0)) {
        act = Some(true);
    }
    if let Some(all) = act {
        let mut s = if free { i32::MAX / 2 } else { *scrap };
        ui.msg = loadout::repair(cat, hp, max, all, &mut s).unwrap_or_else(|e| e);
        if !free {
            *scrap = s;
        }
    }
    let line = format!("Un punto di integrità costa {} rottami. Tra una missione e l'altra il carro non si ripara da solo.", cat.repair_cost);
    for (k, l) in Paint::wrap(&line, w, 13.0).iter().enumerate() {
        p.text(l.clone(), x, y + 106.0 + k as f32 * 16.0, 13.0, hc::DIM, Align::Left);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::systems::loadout::SystemDef;

    fn sys(id: &str) -> SystemDef {
        SystemDef { id: id.into(), ..Default::default() }
    }

    #[test]
    fn the_stock_is_two_systems_the_player_lacks() {
        let cat = Catalog { systems: vec![sys("a"), sys("b"), sys("c")], ..Default::default() };
        let mut lo = Loadout::new("c75");
        assert_eq!(garage_stock(&cat, &lo), vec!["a", "b"]);
        lo.owned.push("a".into());
        assert_eq!(garage_stock(&cat, &lo), vec!["b", "c"]);
    }
}
