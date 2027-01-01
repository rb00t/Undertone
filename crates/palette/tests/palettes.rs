use undertone_palette::*;

fn pictures() -> Vec<(&'static str, Vec<Rgb>)> {
    let ramp = |f: &dyn Fn(u8) -> Rgb| (0..=255u8).map(f).collect::<Vec<_>>();
    vec![
        ("red", vec![Rgb(200, 30, 40); 500]),
        ("black", vec![Rgb(0, 0, 0); 500]),
        ("white", vec![Rgb(255, 255, 255); 500]),
        ("one pixel", vec![Rgb(10, 200, 90)]),
        ("gray", ramp(&|v| Rgb(v, v, v))),
        ("sunset", ramp(&|v| Rgb(v, v / 3, 255 - v))),
        ("yellow", ramp(&|v| Rgb(255, 200 + v / 5, v))),
        ("mixed", (0..3000u32).map(|i| Rgb((i * 7) as u8, (i * 13) as u8, (i * 29) as u8)).collect()),
    ]
}

fn every_palette(mut check: impl FnMut(&str, &WallpaperColors, &Palette)) {
    for (name, pixels) in pictures() {
        let w = analyze(&pixels).unwrap();
        for style in Style::ALL {
            for look in [Look::Light, Look::Dark] {
                check(&format!("{name} {style:?} {look:?}"), &w, &generate(&w, style, look));
            }
        }
    }
}

#[test]
fn hex_round_trips_and_rejects_junk() {
    assert_eq!(Rgb::parse("#1a2b3c").unwrap().hex(), "#1a2b3c");
    for bad in ["1a2b3c", "#12", "#gggggg", "#ééé"] {
        assert_eq!(Rgb::parse(bad), None);
    }
}

#[test]
fn oklch_round_trips() {
    for c in [Rgb(0, 0, 0), Rgb(255, 255, 255), Rgb(18, 120, 240), Rgb(250, 90, 10)] {
        let back = c.oklch().rgb();
        for (a, b) in [(c.0, back.0), (c.1, back.1), (c.2, back.2)] {
            assert!(a.abs_diff(b) <= 1, "{c} became {back}");
        }
    }
}

#[test]
fn contrast_matches_wcag() {
    assert!((contrast(Rgb(0, 0, 0), Rgb(255, 255, 255)) - 21.0).abs() < 0.01);
}

#[test]
fn an_empty_picture_has_no_colors() {
    assert_eq!(analyze(&[]), None);
}

#[test]
fn the_same_picture_gives_the_same_palette() {
    for (_, pixels) in pictures() {
        assert_eq!(analyze(&pixels), analyze(&pixels));
    }
}

#[test]
fn text_is_readable_everywhere() {
    every_palette(|name, _, p| {
        let need = if p.style == Style::Contrast { 7.0 } else { 4.5 };
        for on in [p.background, p.surface, p.selection] {
            assert!(contrast(p.text, on) >= need, "{name}: text on {on}");
        }
        for on in [p.background, p.surface] {
            for (role, c) in [
                ("muted", p.muted),
                ("accent", p.accent),
                ("error", p.error),
                ("warning", p.warning),
                ("success", p.success),
                ("info", p.info),
            ] {
                assert!(contrast(c, on) >= 4.5, "{name}: {role} on {on}");
            }
        }
        assert!(contrast(p.on_accent, p.accent) >= 4.5, "{name}: text on accent");
    });
}

#[test]
fn errors_look_red_and_successes_green() {
    every_palette(|name, _, p| {
        for (c, hue) in [(p.error, 25.0), (p.success, 145.0)] {
            let d = (c.oklch().h - hue + 540.0f64).rem_euclid(360.0) - 180.0;
            assert!(d.abs() <= 40.0, "{name}: {c} is {d} degrees off");
        }
    });
}

#[test]
fn gray_pictures_stay_subdued() {
    let mut seen = 0;
    every_palette(|name, w, p| {
        if w.gray {
            seen += 1;
            assert!(p.accent.oklch().c < 0.06, "{name}: {}", p.accent);
        }
    });
    assert!(seen >= 30);
}

#[test]
fn accents_map_to_themselves() {
    for (accent, color) in Accent::COLORS {
        assert_eq!(nearest_accent(color), accent);
    }
    assert_eq!(nearest_accent(Rgb(120, 122, 125)), Accent::Graphite);
}

#[test]
fn gray_wallpapers_keep_a_gray_mac_in_every_style() {
    for v in [0, 128, 255] {
        let w = analyze(&[Rgb(v, v, v)]).unwrap();
        assert!(w.choices().is_empty());
        for style in Style::ALL {
            let p = generate(&w, style, Look::Dark);
            assert_eq!(nearest_accent(p.accent).name(), "Graphite", "{style:?} {v}");
        }
    }
}

#[test]
fn bright_terminal_colors_differ_from_the_normal_ones() {
    let w = analyze(&[Rgb(32, 96, 192)]).unwrap();
    for style in Style::ALL {
        for look in [Look::Light, Look::Dark] {
            let p = generate(&w, style, look);
            assert!((1..7).all(|i| p.ansi[i] != p.ansi[i + 8]), "{style:?} {look:?}");
        }
    }
}

#[test]
fn the_person_can_pick_another_color_of_the_picture() {
    let mut picture = vec![Rgb(32, 64, 160); 900];
    picture.extend([Rgb(220, 120, 30); 100]);
    let w = analyze(&picture).unwrap();
    let choices = w.choices();
    assert_eq!(choices.len(), 2);
    for c in choices {
        let p = generate(&w.based_on(c), Style::Faithful, Look::Dark);
        let off = (p.accent.oklch().h - c.h).abs();
        assert!(off.min(360.0 - off) < 12.0, "{off}");
        assert!(contrast(p.accent, p.background) >= 4.5);
    }
}

#[test]
fn a_narrow_stripe_is_not_missed() {
    // A fixed step of 100 pixels would line up with this width and skip the stripe.
    let row: Vec<Rgb> = (0..1800)
        .map(|x| if (1210..1290).contains(&x) { Rgb(230, 120, 20) } else { Rgb(16, 24, 64) })
        .collect();
    assert!(analyze(&row.repeat(1110)).unwrap().choices().len() > 1);
}

#[test]
fn stripes_are_found_at_every_width() {
    for (w, h) in [(400, 250), (400, 225), (1800, 660), (1800, 1333), (1800, 1125)] {
        let row: Vec<Rgb> = (0..w)
            .map(|x| if (1..=8).contains(&(x % 25)) { Rgb(230, 120, 20) } else { Rgb(16, 24, 64) })
            .collect();
        let found = analyze(&row.repeat(h)).unwrap();
        let orange: f64 = found.swatches.iter().filter(|s| s.color.l > 0.5).map(|s| s.share).sum();
        assert!((0.27..0.37).contains(&orange), "{w}x{h}: {orange}");
    }
}

#[test]
fn terminal_whites_can_be_read_on_light_backgrounds() {
    for color in [Rgb(20, 130, 130), Rgb(220, 60, 40), Rgb(128, 128, 128)] {
        let w = analyze(&[color]).unwrap();
        for style in Style::ALL {
            let p = generate(&w, style, Look::Light);
            for i in [7, 15] {
                assert!(contrast(p.ansi[i], p.background) >= 3.0, "{style:?} {i} {}", p.ansi[i]);
            }
            assert_ne!(p.ansi[7], p.ansi[15]);
        }
    }
}

#[test]
fn muted_and_mono_can_be_told_apart() {
    let chroma = |p: &Palette| (p.background.oklch().c, p.accent.oklch().c);
    for color in [Rgb(200, 30, 40), Rgb(20, 130, 130), Rgb(60, 80, 200)] {
        let w = analyze(&[color]).unwrap();
        for look in [Look::Light, Look::Dark] {
            let (muted, mono) = (generate(&w, Style::Muted, look), generate(&w, Style::Mono, look));
            let ((back, accent), (mono_back, mono_accent)) = (chroma(&muted), chroma(&mono));
            assert!(mono_back > back * 1.8 && mono_accent > accent * 1.2, "{color} {look:?}");
        }
    }
}
