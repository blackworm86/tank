//! The field workshop (porting phase 5, sub-phase d): js/systems/workshop.js at commit 35266ce. Between missions the
//! player spends scrap on the vehicle: the "Mezzo" tab is the tank screen live (it buys and mounts), the
//! "Riparazioni" tab brings the integrity back. The barracks tab waits for the soldiers' ranks and jobs.

use bevy::prelude::*;

use super::{
    hud::gear_icon,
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
        loadout::{self, Catalog, Loadout},
    },
};

/// The tabs' names (keys 1 and 2).
pub const TABS: [&str; 2] = ["Mezzo", "Riparazioni"];

/// This garage's stock: the first two advanced systems in the catalogue the player does not own (the JS draws them
/// at random per garage; with one field workshop the port keeps them fixed until the campaign brings garages).
pub fn garage_stock(cat: &Catalog, lo: &Loadout) -> Vec<String> {
    cat.systems.iter().map(|s| s.id.clone()).filter(|id| !lo.owned.contains(id)).take(2).collect()
}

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
    mut guns: Query<&mut Gun>,
) -> Result<(), String> {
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
    } else {
        let (Some(cat), Some(mut scrap)) = (res.0, res.3) else { return Err(crate::hud_err!("il carico del carro non è pronto")) };
        let Some(b) = battle.as_mut() else { return Err(crate::hud_err!("la battaglia non è pronta")) };
        let max = b.tank_max;
        draw_repairs(p, &cat, &mut b.tank_hp, max, &mut scrap.0, &mut ui, x0 + 24.0, top, pw - 48.0);
    }
    if !ui.msg.is_empty() {
        p.text(ui.msg.clone(), x0 + pw / 2.0, y0 + ph - 34.0, 14.0, hex("#ffe08a"), Align::Center);
    }
    p.text("Esc: torna al campo   ·   1-2: schede   ·   il gioco è in pausa", x0 + pw / 2.0, y0 + ph - 14.0, 13.0, hc::DIM, Align::Center);
    Ok(())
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
