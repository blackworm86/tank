//! The loading screen (km-2, the director's choice "c"): while a big map is made in the background
//! ([`Generating`]), the window shows the stages of its making ([`GEN_STAGES`]) and a bar, in the interface's
//! colours, with a camera of its own (the game's camera comes with the map). It goes when the map is in.

use bevy::prelude::*;

use super::paint::{HudFonts, hc};
use crate::world::{GEN_STAGES, Generating};

/// The loading screen's root (and its camera).
#[derive(Component)]
pub struct LoadingRoot;

/// One stage's line, by its index in [`GEN_STAGES`].
#[derive(Component)]
pub struct StageLine(pub usize);

/// The bar's fill.
#[derive(Component)]
pub struct LoadingFill;

/// The line under the bar: the share done and the seconds gone.
#[derive(Component)]
pub struct LoadingNote;

/// Draws the loading screen while a map is made in the background.
pub struct LoadingViewPlugin;

impl Plugin for LoadingViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (show_loading, update_loading).chain());
    }
}

/// A stage's line as the screen writes it: what it is, and whether it is done, under way or to come.
pub fn stage_line(k: usize, under_way: usize) -> (String, Color) {
    let name = GEN_STAGES[k].0;
    if k < under_way {
        (format!("{name} — fatto"), hc::OK)
    } else if k == under_way {
        (format!("{name} …"), hc::GOLD)
    } else {
        (name.to_owned(), hc::DIM)
    }
}

/// Spawns the screen when a background generation starts, takes it away when the map is in.
fn show_loading(mut commands: Commands, gen_: Option<Res<Generating>>, fonts: Option<Res<HudFonts>>, roots: Query<Entity, With<LoadingRoot>>) {
    match (gen_.is_some(), roots.is_empty()) {
        (true, true) => {}
        (false, false) => {
            for e in &roots {
                commands.entity(e).despawn();
            }
            return;
        }
        _ => return,
    }
    let font = fonts.map(|f| (f.regular.clone(), f.bold.clone()));
    let text = |size: f32, bold: bool| TextFont {
        font: font.as_ref().map_or_else(Default::default, |f| if bold { f.1.clone() } else { f.0.clone() }).into(),
        font_size: bevy::text::FontSize::Px(size),
        ..default()
    };
    commands.spawn((Camera2d, Camera { order: 100, ..default() }, LoadingRoot));
    commands
        .spawn((
            LoadingRoot,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                position_type: PositionType::Absolute,
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(10.0),
                ..default()
            },
            BackgroundColor(Color::srgb(0.07, 0.05, 0.04)),
            GlobalZIndex(50),
        ))
        .with_children(|c| {
            c.spawn((Text::new("Rustline Commander"), text(18.0, false), TextColor(hc::DIM)));
            c.spawn((Text::new("Generazione della mappa"), text(34.0, true), TextColor(hc::TEXT), Node { margin: UiRect::bottom(Val::Px(18.0)), ..default() }));
            for k in 0..GEN_STAGES.len() {
                let (s, col) = stage_line(k, 0);
                c.spawn((Text::new(s), text(20.0, false), TextColor(col), StageLine(k)));
            }
            c.spawn((
                Node {
                    width: Val::Px(520.0),
                    height: Val::Px(16.0),
                    margin: UiRect::top(Val::Px(22.0)),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BorderColor::all(hc::EDGE),
                BackgroundColor(hc::PANEL),
            ))
            .with_children(|b| {
                b.spawn((Node { width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(hc::GOLD), LoadingFill));
            });
            c.spawn((Text::new(""), text(16.0, false), TextColor(hc::DIM), LoadingNote));
        });
}

/// Each frame: the stages' lines, the bar and the note follow the generation.
fn update_loading(
    gen_: Option<Res<Generating>>,
    mut lines: Query<(&StageLine, &mut Text, &mut TextColor), Without<LoadingNote>>,
    mut fill: Query<&mut Node, With<LoadingFill>>,
    mut note: Query<&mut Text, (With<LoadingNote>, Without<StageLine>)>,
) {
    let Some(g) = gen_ else { return };
    let p = g.now();
    for (l, mut t, mut c) in &mut lines {
        let (s, col) = stage_line(l.0, p.stage);
        if t.0 != s {
            t.0 = s;
        }
        c.0 = col;
    }
    let done = p.done();
    for mut n in &mut fill {
        n.width = Val::Percent(done * 100.0);
    }
    for mut t in &mut note {
        t.0 = format!("{:.0} %  ·  {:.0} s", done * 100.0, p.started.elapsed().as_secs_f32());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stages_before_are_done_the_one_under_way_is_marked_the_rest_to_come() {
        assert_eq!(stage_line(0, 2).0, "Rilievo ed erosione — fatto");
        assert_eq!(stage_line(2, 2), ("Conche e laghi …".to_owned(), hc::GOLD));
        assert_eq!(stage_line(5, 2), ("Edifici".to_owned(), hc::DIM));
    }

    #[test]
    fn the_shares_of_the_stages_make_the_whole() {
        let sum: f32 = GEN_STAGES.iter().map(|s| s.1).sum();
        assert!((sum - 1.0).abs() < 1e-4, "{sum}");
    }
}
