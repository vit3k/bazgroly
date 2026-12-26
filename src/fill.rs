use crate::bitmap::{Bitmap, Rgba, over};
use crate::stroke::Rgb;

/// Dopuszczalna suma różnic R, G i B względem klikniętego miejsca.
// Dobrane na rysunkach. Do sprawdzenia na prawdziwych zdjęciach w zadaniu 5.
pub const DEFAULT_TOLERANCE: u16 = 90;

/// O tyle pikseli kolor wchodzi pod półprzezroczyste brzegi kresek, żeby nie została jasna obwódka.
const EDGE: usize = 2;

/// Farba nie ma szumu jak zdjęcie, więc nawet blada kreska ma być granicą.
const PAINT_TOLERANCE: u16 = 30;

/// Wokół farby zamykamy szczeliny do dwóch takich promieni, bo kredka zostawia w konturze dziurki.
const GAP: usize = 4;

/// Zakątki do tylu pikseli dopełniamy po zamknięciu szczelin, np. ostre rogi.
const POCKET: usize = 600;

/// Obszar o kolorze podobnym do klikniętego. `image` to widoczny obraz, `paint` sama farba.
pub(crate) fn region(
    image: &Bitmap,
    paint: &Bitmap,
    x: usize,
    y: usize,
    tolerance: u16,
) -> Vec<bool> {
    let (width, height) = (image.width(), image.height());
    let target = image.pixel(x, y);
    let similar: Vec<bool> = image
        .pixels()
        .iter()
        .zip(paint.pixels())
        .map(|(p, paint)| {
            let limit = if paint[3] > 0 {
                tolerance.min(PAINT_TOLERANCE)
            } else {
                tolerance
            };
            let difference: u16 = (0..3).map(|c| u16::from(p[c].abs_diff(target[c]))).sum();
            difference <= limit
        })
        .collect();

    // Szczeliny zamyka tylko farba. Zdjęcie ma szum, który dziurawiłby wypełnienie.
    let walls = similar
        .iter()
        .zip(paint.pixels())
        .map(|(&similar, p)| !similar && p[3] > 0)
        .collect();
    let near_wall = dilate(walls, width, GAP);
    if near_wall[y * width + x] {
        // Kliknięcie w wąskie miejsce albo w środek kredkowej faktury.
        return flood(&similar, width, height, x, y);
    }
    let open: Vec<bool> = similar
        .iter()
        .zip(&near_wall)
        .map(|(&similar, &near)| similar && !near)
        .collect();
    let mut inside = dilate(flood(&open, width, height, x, y), width, GAP);
    for (inside, &similar) in inside.iter_mut().zip(&similar) {
        *inside &= similar;
    }
    fill_pockets(&mut inside, &similar, width);
    inside
}

/// Powiększa zaznaczenie o `radius` pikseli w każdą stronę, kwadratowo.
fn dilate(mut mask: Vec<bool>, width: usize, radius: usize) -> Vec<bool> {
    let height = mask.len() / width;
    let mut spread = |count: usize, length: usize, index: &dyn Fn(usize, usize) -> usize| {
        let mut line = vec![false; length];
        for n in 0..count {
            for (k, value) in line.iter_mut().enumerate() {
                *value = mask[index(n, k)];
            }
            // Do tej pozycji (bez niej) wszystko jest już zaznaczone.
            let mut done = 0;
            for (k, &marked) in line.iter().enumerate() {
                if marked {
                    let end = (k + radius + 1).min(length);
                    for m in done.max(k.saturating_sub(radius))..end {
                        mask[index(n, m)] = true;
                    }
                    done = end;
                }
            }
        }
    };
    spread(height, width, &|y, x| y * width + x);
    spread(width, height, &|x, y| y * width + x);
    mask
}

/// Piksele przechodnie połączone bokami z punktem startu.
fn flood(passable: &[bool], width: usize, height: usize, x: usize, y: usize) -> Vec<bool> {
    let mut inside = vec![false; passable.len()];
    let mut seeds = vec![(x, y)];
    while let Some((x, y)) = seeds.pop() {
        let row = y * width;
        if inside[row + x] {
            continue;
        }
        let free = |inside: &[bool], i: usize| passable[i] && !inside[i];
        let mut left = x;
        while left > 0 && free(&inside, row + left - 1) {
            left -= 1;
        }
        let mut right = x + 1;
        while right < width && free(&inside, row + right) {
            right += 1;
        }
        inside[row + left..row + right].fill(true);

        for next in [y.checked_sub(1), (y + 1 < height).then_some(y + 1)] {
            let Some(next) = next else { continue };
            let mut open = false;
            for x in left..right {
                let is_free = free(&inside, next * width + x);
                if is_free && !open {
                    seeds.push((x, next));
                }
                open = is_free;
            }
        }
    }
    inside
}

/// Dołącza małe, zamknięte resztki przy brzegu. Większe prowadzą już na drugą stronę konturu.
fn fill_pockets(inside: &mut [bool], similar: &[bool], width: usize) {
    let mut seen = vec![false; inside.len()];
    let mut pocket = Vec::new();
    for start in 0..inside.len() {
        let touches = |i: usize| neighbours(i, width, inside.len()).any(|n| inside[n]);
        if !similar[start] || inside[start] || seen[start] || !touches(start) {
            continue;
        }
        pocket.clear();
        pocket.push(start);
        seen[start] = true;
        let mut closed = true;
        let mut next = 0;
        while next < pocket.len() && closed {
            for n in neighbours(pocket[next], width, inside.len()) {
                if !similar[n] || inside[n] {
                    continue;
                }
                if !seen[n] {
                    seen[n] = true;
                    pocket.push(n);
                } else if !pocket.contains(&n) {
                    // Należy do resztki, którą wcześniej uznano za zbyt dużą.
                    closed = false;
                }
            }
            closed &= pocket.len() <= POCKET;
            next += 1;
        }
        if closed {
            pocket.iter().for_each(|&i| inside[i] = true);
        }
    }
}

fn neighbours(i: usize, width: usize, len: usize) -> impl Iterator<Item = usize> {
    let x = i % width;
    [
        (x > 0).then(|| i - 1),
        (x + 1 < width).then_some(i + 1),
        i.checked_sub(width),
        (i + width < len).then_some(i + width),
    ]
    .into_iter()
    .flatten()
}

/// Koloruje obszar na warstwie farby.
pub(crate) fn paint(paint: &mut Bitmap, mut inside: Vec<bool>, color: Rgb) {
    let width = paint.width();
    let pixels = paint.pixels_mut();
    let mut edge: Vec<usize> = Vec::new();
    for (i, pixel) in pixels.iter_mut().enumerate() {
        if inside[i] {
            *pixel = [color[0], color[1], color[2], 255];
            edge.push(i);
        }
    }

    for _ in 0..EDGE {
        let mut next = Vec::new();
        for i in edge {
            for n in neighbours(i, width, pixels.len()) {
                // Sam brzeg zdjęcia (bez farby) zostaje nietknięty.
                if !inside[n] && (1..255).contains(&pixels[n][3]) {
                    inside[n] = true;
                    pixels[n] = under(pixels[n], color);
                    next.push(n);
                }
            }
        }
        edge = next;
    }
}

fn under(top: Rgba, color: Rgb) -> Rgba {
    let [r, g, b, a] = top;
    over(
        [r, g, b],
        f32::from(a) / 255.0,
        [color[0], color[1], color[2], 255],
    )
}
