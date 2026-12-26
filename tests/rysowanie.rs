use std::sync::Arc;

use bazgroly::{
    Bitmap, Brush, DEFAULT_TOLERANCE, Drawing, MOUSE_PRESSURE, Rect, Rgba, Sample, Tool, UNDO_STEPS,
};

const W: usize = 200;
const H: usize = 150;
const ALL: Rect = Rect {
    x0: 0,
    y0: 0,
    x1: W,
    y1: H,
};
const WHITE: Rgba = [255; 4];
const RED: [u8; 3] = [220, 30, 30];
const BLUE: [u8; 3] = [30, 60, 200];

fn brush(tool: Tool, color: [u8; 3], size: f32) -> Brush {
    Brush { tool, color, size }
}

/// Kreska o stałym nacisku, próbki co 5 ms.
fn stroke(d: &mut Drawing, brush: Brush, pressure: f32, points: &[(f32, f32)]) {
    let sample = |i: usize| Sample {
        x: points[i].0,
        y: points[i].1,
        pressure,
        time: i as f64 * 0.005,
    };
    d.begin_stroke(brush, sample(0));
    for i in 1..points.len() {
        d.extend_stroke(sample(i));
    }
    d.end_stroke();
}

/// Tło z pionowymi pasami, żeby każda zmiana była widoczna.
fn photo() -> Arc<Bitmap> {
    let pixels = (0..W * H)
        .map(|i| [(i % W) as u8, (i / W) as u8, 90, 255])
        .collect();
    Arc::new(Bitmap::from_pixels(W, H, pixels).unwrap())
}

fn seen(d: &Drawing, x: usize, y: usize) -> Rgba {
    d.composite(Rect {
        x0: x,
        y0: y,
        x1: x + 1,
        y1: y + 1,
    })[0]
}

fn opaque([r, g, b]: [u8; 3]) -> Rgba {
    [r, g, b, 255]
}

/// Liczba zamalowanych pikseli w kolumnie.
fn thickness(d: &Drawing, x: usize) -> usize {
    (0..H).filter(|&y| d.paint().pixel(x, y)[3] > 127).count()
}

/// Czarna ramka od (40, 40) do (120, 100).
fn frame(d: &mut Drawing, tool: Tool) {
    let corners = [
        (40.0, 40.0),
        (120.0, 40.0),
        (120.0, 100.0),
        (40.0, 100.0),
        (40.0, 40.0),
    ];
    for side in corners.windows(2) {
        stroke(d, brush(tool, [0; 3], 8.0), MOUSE_PRESSURE, side);
    }
}

#[test]
fn nowa_kartka_jest_biala_i_pusta() {
    let d = Drawing::new(W, H);
    assert!(d.is_blank());
    assert!(d.composite(ALL).iter().all(|&p| p == WHITE));
    assert!(!d.can_undo() && !d.can_redo());
}

#[test]
fn samo_zdjecie_nie_jest_pusta_kartka() {
    let mut d = Drawing::new(W, H);
    assert!(d.set_background(Some(photo())));
    assert!(!d.is_blank());
}

#[test]
fn tlo_o_zlym_rozmiarze_jest_odrzucane() {
    let mut d = Drawing::new(W, H);
    assert!(!d.set_background(Some(Arc::new(Bitmap::transparent(10, 10)))));
    assert!(!d.can_undo());
    assert!(Drawing::from_layers(Some(photo()), Bitmap::transparent(10, 10)).is_none());
}

#[test]
fn klikniecie_zostawia_kropke() {
    let mut d = Drawing::new(W, H);
    stroke(
        &mut d,
        brush(Tool::Paintbrush, RED, 20.0),
        1.0,
        &[(50.0, 50.0)],
    );
    assert_eq!(seen(&d, 50, 50), opaque(RED));
    assert_eq!(seen(&d, 50, 65), WHITE);
}

#[test]
fn kreska_dochodzi_do_ostatniej_probki() {
    let mut d = Drawing::new(W, H);
    stroke(
        &mut d,
        brush(Tool::Paintbrush, RED, 6.0),
        1.0,
        &[(20.0, 20.0), (60.0, 20.0), (100.0, 80.0)],
    );
    assert_eq!(seen(&d, 20, 20), opaque(RED));
    assert_eq!(seen(&d, 99, 79), opaque(RED));
}

#[test]
fn zakret_jest_zaokraglony() {
    let mut d = Drawing::new(W, H);
    stroke(
        &mut d,
        brush(Tool::Paintbrush, RED, 4.0),
        1.0,
        &[(20.0, 20.0), (120.0, 20.0), (120.0, 120.0)],
    );
    assert_eq!(seen(&d, 120, 20), WHITE);
}

#[test]
fn nacisk_zmienia_grubosc_gumki() {
    let line = [(20.0, 75.0), (100.0, 75.0), (180.0, 75.0)];
    let width = |pressure| {
        let mut d = Drawing::new(W, H);
        d.fill(0, 0, RED, 0);
        stroke(&mut d, brush(Tool::Eraser, RED, 40.0), pressure, &line);
        H - thickness(&d, 100)
    };
    let (light, medium, full) = (width(0.0), width(0.4), width(1.0));
    assert!(light >= 8, "lekki dotyk ma ścierać: {light}");
    assert!(light < medium && medium < full, "{light} {medium} {full}");
    assert_eq!(full, 40);
}

#[test]
fn nacisk_zmienia_krycie_pedzla_i_kredki_a_nie_grubosc() {
    let line = [(20.0, 75.0), (180.0, 75.0)];
    for tool in [Tool::Paintbrush, Tool::Crayon] {
        let draw = |pressure| {
            let mut d = Drawing::new(W, H);
            stroke(&mut d, brush(tool, RED, 40.0), pressure, &line);
            let rows = (0..H)
                .filter(|&y| (60..140).any(|x| d.paint().pixel(x, y)[3] > 0))
                .count();
            let ink: u64 = d.paint().pixels().iter().map(|p| u64::from(p[3])).sum();
            (rows, ink)
        };
        let ((light_rows, light_ink), (full_rows, full_ink)) = (draw(0.1), draw(1.0));
        assert!(light_rows.abs_diff(full_rows) <= 1, "{tool:?}");
        assert!(light_ink > 0 && light_ink * 3 < full_ink * 2, "{tool:?}");
    }
}

#[test]
fn lekka_kreska_pedzla_jest_widoczna_i_rowna() {
    let mut d = Drawing::new(W, H);
    let there_and_back = [(20.0, 75.0), (180.0, 75.0), (20.0, 75.0)];
    stroke(
        &mut d,
        brush(Tool::Paintbrush, RED, 40.0),
        0.0,
        &there_and_back,
    );
    let alpha = d.paint().pixel(100, 75)[3];
    assert!((20..40).contains(&alpha), "{alpha}");
    assert!((30..90).all(|x| d.paint().pixel(x, 75)[3] == alpha));
}

#[test]
fn skok_nacisku_jest_wygladzany() {
    let mut d = Drawing::new(W, H);
    let b = brush(Tool::Paintbrush, RED, 40.0);
    let sample = |x: f32, pressure, time| Sample {
        x,
        y: 75.0,
        pressure,
        time,
    };
    d.begin_stroke(b, sample(20.0, 0.2, 0.0));
    for i in 1..30 {
        // Jedna próbka wyskakuje do pełnego nacisku.
        let pressure = if i == 15 { 1.0 } else { 0.2 };
        d.extend_stroke(sample(
            20.0 + 5.0 * i as f32,
            pressure,
            f64::from(i) * 0.005,
        ));
    }
    d.end_stroke();
    let alpha = |x| d.paint().pixel(x, 75)[3];
    let (usual, strongest) = (alpha(50), (30..160).map(alpha).max().unwrap());
    assert!(strongest > usual && strongest < 204, "{usual} {strongest}");
}

#[test]
fn kredka_ma_fakture_i_nie_ciemnieje_w_jednej_kresce() {
    let once = [(20.0, 75.0), (180.0, 75.0)];
    let b = brush(Tool::Crayon, RED, 40.0);
    let mut d = Drawing::new(W, H);
    stroke(&mut d, b, 0.3, &once);
    let alpha = |d: &Drawing| -> Vec<u8> { (60..140).map(|x| d.paint().pixel(x, 75)[3]).collect() };
    let single = alpha(&d);
    assert!(single.contains(&0) && single.iter().any(|&a| a > 60));

    let mut d = Drawing::new(W, H);
    stroke(&mut d, b, 0.3, &[once[0], once[1], once[0], once[1]]);
    assert_eq!(alpha(&d), single);
}

#[test]
fn gumka_sciera_farbe_ale_nie_tlo() {
    let mut d = Drawing::new(W, H);
    d.set_background(Some(photo()));
    let before = d.composite(ALL);
    let line = [(20.0, 75.0), (180.0, 75.0)];
    stroke(&mut d, brush(Tool::Paintbrush, RED, 20.0), 1.0, &line);
    assert_ne!(d.composite(ALL), before);

    stroke(&mut d, brush(Tool::Eraser, RED, 60.0), 1.0, &line);
    assert_eq!(d.composite(ALL), before);
    assert_eq!(**d.background().unwrap(), *photo());
}

#[test]
fn wypelnianie_zatrzymuje_sie_na_kresce() {
    let mut d = Drawing::new(W, H);
    frame(&mut d, Tool::Paintbrush);
    d.fill(80, 70, BLUE, DEFAULT_TOLERANCE);

    assert_eq!(seen(&d, 80, 70), opaque(BLUE));
    assert_eq!(seen(&d, 80, 40), [0, 0, 0, 255], "kreska zostaje");
    assert_eq!(seen(&d, 10, 10), WHITE, "na zewnątrz nic się nie zmienia");
    // Między wypełnieniem a kreską nie ma jasnej obwódki.
    for y in 40..70 {
        let p = seen(&d, 80, y);
        assert!(
            p[0] <= BLUE[0] && p[1] <= BLUE[1],
            "jasny piksel {y}: {p:?}"
        );
    }
}

#[test]
fn wypelnianie_zatrzymuje_sie_na_zdjeciu_i_go_nie_zmienia() {
    // Kolorowanka: biel z czarną pionową linią.
    let line = |x: usize| (100..104).contains(&x);
    let pixels = (0..W * H)
        .map(|i| if line(i % W) { [0, 0, 0, 255] } else { WHITE })
        .collect();
    let page = Arc::new(Bitmap::from_pixels(W, H, pixels).unwrap());
    let mut d = Drawing::new(W, H);
    d.set_background(Some(page.clone()));
    d.fill(10, 10, BLUE, DEFAULT_TOLERANCE);

    for x in 0..W {
        let expected = match x {
            0..100 => opaque(BLUE),
            100..104 => [0, 0, 0, 255],
            _ => WHITE,
        };
        assert_eq!(seen(&d, x, 75), expected, "kolumna {x}");
    }
    assert_eq!(**d.background().unwrap(), *page);

    stroke(&mut d, brush(Tool::Eraser, RED, 20.0), 1.0, &[(50.0, 75.0)]);
    assert_eq!(seen(&d, 50, 75), WHITE, "gumka ściera wypełnienie");
}

#[test]
fn tolerancja_decyduje_o_zasiegu() {
    let pixels = (0..W * H)
        .map(|i| {
            if i % W < 100 {
                WHITE
            } else {
                [245, 245, 245, 255]
            }
        })
        .collect();
    let page = Arc::new(Bitmap::from_pixels(W, H, pixels).unwrap());
    let filled = |tolerance| {
        let mut d = Drawing::new(W, H);
        d.set_background(Some(page.clone()));
        d.fill(10, 10, BLUE, tolerance);
        seen(&d, 150, 75) == opaque(BLUE)
    };
    assert!(!filled(29));
    assert!(filled(30));
}

#[test]
fn cofnij_i_ponow_odtwarzaja_dokladnie_kazdy_krok() {
    let mut d = Drawing::new(W, H);
    let state = |d: &Drawing| (d.paint().clone(), d.background().cloned());
    let line = [(10.0, 10.0), (90.0, 120.0), (190.0, 30.0)];
    let mut states = vec![state(&d)];
    let steps: [&dyn Fn(&mut Drawing); 6] = [
        &|d| stroke(d, brush(Tool::Crayon, RED, 30.0), 0.5, &line),
        &|d| frame(d, Tool::Paintbrush),
        &|d| d.fill(80, 70, BLUE, DEFAULT_TOLERANCE),
        &|d| assert!(d.set_background(Some(photo()))),
        &|d| stroke(d, brush(Tool::Eraser, RED, 25.0), 0.7, &line),
        &|d| assert!(d.set_background(None)),
    ];
    for step in steps {
        step(&mut d);
        states.push(state(&d));
    }

    // Ramka to cztery kreski, więc porównujemy tylko stany z listy.
    let undo_counts = [1, 1, 1, 1, 4, 1];
    for (count, expected) in undo_counts.iter().zip(states.iter().rev().skip(1)) {
        (0..*count).for_each(|_| d.undo());
        assert!(state(&d) == *expected);
    }
    assert!(!d.can_undo() && d.is_blank());

    for (count, expected) in undo_counts.iter().rev().zip(states.iter().skip(1)) {
        (0..*count).for_each(|_| d.redo());
        assert!(state(&d) == *expected);
    }
    assert!(!d.can_redo());
}

#[test]
fn historia_ma_limit_a_nowa_zmiana_kasuje_ponow() {
    let mut d = Drawing::new(W, H);
    let dot = |d: &mut Drawing, i: usize| {
        let at = (5.0 + 7.0 * i as f32, 20.0);
        stroke(d, brush(Tool::Paintbrush, RED, 4.0), 1.0, &[at]);
    };
    (0..UNDO_STEPS + 5).for_each(|i| dot(&mut d, i));
    let mut steps = 0;
    while d.can_undo() {
        d.undo();
        steps += 1;
    }
    assert_eq!(steps, UNDO_STEPS);
    assert!(d.can_redo());
    dot(&mut d, 27);
    assert!(!d.can_redo());
}

#[test]
fn zmiana_bez_skutku_nie_tworzy_kroku() {
    let mut d = Drawing::new(W, H);
    let line = [(20.0, 75.0), (180.0, 75.0)];
    stroke(&mut d, brush(Tool::Eraser, RED, 20.0), 1.0, &line);
    let outside = [(-500.0, -500.0), (-400.0, 9000.0)];
    stroke(&mut d, brush(Tool::Paintbrush, RED, 20.0), 1.0, &outside);
    d.fill(W, H, RED, 0);
    d.end_stroke();
    assert!(!d.can_undo());
}

#[test]
fn cofniecie_w_trakcie_kreski_usuwa_te_kreske() {
    let mut d = Drawing::new(W, H);
    let sample = Sample {
        x: 50.0,
        y: 50.0,
        pressure: 1.0,
        time: 0.0,
    };
    d.begin_stroke(brush(Tool::Paintbrush, RED, 20.0), sample);
    d.undo();
    assert!(d.is_blank());
}

#[test]
fn zgloszony_fragment_obejmuje_wszystkie_zmiany() {
    let mut d = Drawing::new(W, H);
    assert_eq!(d.take_dirty(), Some(ALL));
    assert_eq!(d.take_dirty(), None);

    let before = d.composite(ALL);
    stroke(
        &mut d,
        brush(Tool::Paintbrush, RED, 10.0),
        1.0,
        &[(30.0, 30.0), (60.0, 40.0)],
    );
    let dirty = d.take_dirty().unwrap();
    assert!(dirty.width() < W && dirty.height() < H);
    for (i, (a, b)) in before.iter().zip(d.composite(ALL)).enumerate() {
        let (x, y) = (i % W, i / W);
        let inside = (dirty.x0..dirty.x1).contains(&x) && (dirty.y0..dirty.y1).contains(&y);
        assert!(inside || *a == b, "zmiana poza fragmentem: {x},{y}");
    }
}

#[test]
fn wypelnianie_nie_przecieka_przez_kontur_z_kredki() {
    for size in [16.0, 24.0, 48.0] {
        let mut d = Drawing::new(W, H);
        let points: Vec<_> = (0..=40)
            .map(|i| {
                let angle = i as f32 / 40.0 * std::f32::consts::TAU;
                (100.0 + 55.0 * angle.cos(), 75.0 + 45.0 * angle.sin())
            })
            .collect();
        stroke(&mut d, brush(Tool::Crayon, [0; 3], size), 0.7, &points);
        d.fill(100, 75, BLUE, DEFAULT_TOLERANCE);
        assert_eq!(seen(&d, 100, 75), opaque(BLUE));
        assert_eq!(seen(&d, 2, 2), WHITE, "wyciek przy grubości {size}");
    }
}

#[test]
fn wypelnianie_dochodzi_do_ostrych_rogow() {
    let mut d = Drawing::new(W, H);
    let corners = [(20.0, 120.0), (180.0, 120.0), (180.0, 60.0), (20.0, 120.0)];
    for side in corners.windows(2) {
        stroke(&mut d, brush(Tool::Paintbrush, [0; 3], 6.0), 1.0, side);
    }
    d.fill(150, 100, BLUE, DEFAULT_TOLERANCE);
    // Wewnątrz trójkąta nie zostaje nic jasnego.
    for x in 25..175 {
        let top = 120.0 - (x as f32 - 20.0) * 60.0 / 160.0;
        for y in top.ceil() as usize..120 {
            let p = seen(&d, x, y);
            assert!(p[0] < 128, "jasny piksel {x},{y}: {p:?}");
        }
    }
}

#[test]
fn wypelnianie_waskiego_miejsca_dziala() {
    let mut d = Drawing::new(W, H);
    for y in [70.0, 82.0] {
        let line = [(-10.0, y), (210.0, y)];
        stroke(&mut d, brush(Tool::Paintbrush, [0; 3], 6.0), 1.0, &line);
    }
    d.fill(100, 76, BLUE, DEFAULT_TOLERANCE);
    assert_eq!(seen(&d, 10, 76), opaque(BLUE));
    assert_eq!(seen(&d, 100, 20), WHITE);
}

#[test]
fn nacisk_dziala_takze_przy_stojacym_zegarze() {
    let mut d = Drawing::new(W, H);
    let sample = |i: usize| Sample {
        x: 20.0 + i as f32,
        y: 75.0,
        pressure: i as f32 / 160.0,
        time: 0.0,
    };
    d.begin_stroke(brush(Tool::Paintbrush, RED, 40.0), sample(0));
    (1..=160).for_each(|i| d.extend_stroke(sample(i)));
    d.end_stroke();
    let alpha = |x| u16::from(d.paint().pixel(x, 75)[3]);
    assert!(alpha(170) > 2 * alpha(5));
}

#[test]
fn polowa_nacisku_daje_najwyzej_polowe_krycia_pedzla() {
    let mut d = Drawing::new(W, H);
    let line = [(20.0, 75.0), (180.0, 75.0)];
    stroke(&mut d, brush(Tool::Paintbrush, RED, 40.0), 0.5, &line);
    let alpha = d.paint().pixel(100, 75)[3];
    assert!((100..=128).contains(&alpha), "{alpha}");
}

#[test]
fn blady_kontur_zatrzymuje_wypelnianie() {
    let mut d = Drawing::new(W, H);
    let corners = [
        (40.0, 40.0),
        (120.0, 40.0),
        (120.0, 100.0),
        (40.0, 100.0),
        (40.0, 40.0),
    ];
    for side in corners.windows(2) {
        stroke(&mut d, brush(Tool::Paintbrush, BLUE, 12.0), 0.0, side);
    }
    d.fill(80, 70, RED, DEFAULT_TOLERANCE);
    assert_eq!(seen(&d, 80, 70), opaque(RED));
    assert_eq!(seen(&d, 10, 10), WHITE);
}
