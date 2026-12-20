pub use sheet_leaf::surface_theme::{from_surface, ground_of, surface_of};

#[cfg(all(test, feature = "web"))]
mod tests {
    use super::*;
    use cartography::canvas::backdrop_surface::SurfaceTheme;
    use sheet_leaf::{ColorF, SheetLeaf, contrast_ratio};
    use vector_sheet::{Anchor, Face, Op, Paint, Role, VectorSheet};

    fn text_sheet(role: Role) -> VectorSheet {
        let text = |t: &str| Op::Text {
            x: 0.0,
            y: 0.0,
            size: 12.0,
            text: t.into(),
            anchor: Anchor::Start,
            face: Face::Reading,
            paint: Paint::new(role),
        };
        VectorSheet {
            width: 100.0,
            height: 20.0,
            ops: vec![text("Dm7"), text("G7"), text("Cmaj7"), text("1")],
        }
    }

    #[test]
    fn text_in_the_ink_and_accent_roles_meets_aa_on_every_theme_and_mode() {
        let appearance = crate::appearance::Appearance::default();
        let mut worst = (f32::MAX, String::new());
        let mut checked = 0;
        for (id, _) in appearance.themes() {
            for mode in appearance.modes() {
                let Ok(candidate) = appearance.with_choice(crate::appearance::ThemeChoice::new(
                    id.clone(),
                    Some(mode.clone()),
                )) else {
                    continue;
                };
                let tabard::ThemePresentation::Derived(palette) =
                    candidate.resolved().presentation.clone()
                else {
                    continue;
                };
                let surface = surface_of(&palette);
                let ground = ground_of(&surface);
                let theme = from_surface(&surface);
                for role in [Role::Ink, Role::Accent] {
                    let leaf = SheetLeaf::new(text_sheet(role), theme)
                        .unwrap()
                        .on_ground(ground);
                    for run in leaf.texts() {
                        let ratio = contrast_ratio(run.colour, ground);
                        checked += 1;
                        if ratio < worst.0 {
                            worst = (
                                ratio,
                                format!("{id} {} {role:?} {:?}", mode.as_key(), run.text),
                            );
                        }
                        assert!(
                            ratio >= 4.5,
                            "{id} {} {role:?} text {:?} has contrast {ratio:.2}, under AA 4.5",
                            mode.as_key(),
                            run.text
                        );
                    }
                }
            }
        }
        assert!(
            checked >= 4 * 2 * 4,
            "the built-in themes were not walked: {checked}"
        );
        eprintln!(
            "lowest text contrast over {checked} runs: {:.2} ({})",
            worst.0, worst.1
        );
    }

    #[test]
    fn the_host_default_surface_theme_also_meets_aa() {
        let surface = SurfaceTheme::default();
        let ground = ColorF {
            r: surface.ground[0],
            g: surface.ground[1],
            b: surface.ground[2],
            a: 1.0,
        };
        let leaf = SheetLeaf::new(text_sheet(Role::Ink), from_surface(&surface))
            .unwrap()
            .on_ground(ground_of(&surface));
        for run in leaf.texts() {
            assert!(contrast_ratio(run.colour, ground) >= 4.5);
        }
    }
}
