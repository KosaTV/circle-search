//! QR codes, decoded in-process with `rqrr`.

use gtk::cairo;

pub fn decode(image: &cairo::ImageSurface) -> Option<String> {
    let (w, h) = (image.width() as usize, image.height() as usize);
    let stride = image.stride() as usize;
    let mut luma = vec![0u8; w * h];
    image
        .with_data(|data| {
            for y in 0..h {
                for x in 0..w {
                    let i = y * stride + x * 4;
                    let (b, g, r) = (data[i] as u32, data[i + 1] as u32, data[i + 2] as u32);
                    luma[y * w + x] = ((r * 299 + g * 587 + b * 114) / 1000) as u8;
                }
            }
        })
        .ok()?;

    let mut prepared = rqrr::PreparedImage::prepare_from_greyscale(w, h, |x, y| luma[y * w + x]);
    prepared.detect_grids().into_iter().find_map(|grid| grid.decode().ok().map(|(_, content)| content))
}

#[cfg(test)]
mod tests {
    use super::*;

    // "circle-search", generated with python qrcode
    fn render(scale: i32) -> cairo::ImageSurface {
        const CODE: [&str; 21] = [
            "#######...###.#######",
            "#.....#.#.#...#.....#",
            "#.###.#.#.###.#.###.#",
            "#.###.#.###.#.#.###.#",
            "#.###.#...#.#.#.###.#",
            "#.....#...##..#.....#",
            "#######.#.#.#.#######",
            "........#............",
            "#.....#.#..#.##..###.",
            ".###....###.#.##.....",
            ".##...###.#.###..###.",
            ".###....#...##.#.####",
            ".##..##.#.##.#.....##",
            "........#.#..#..#.#.#",
            "#######..#####.#...#.",
            "#.....#..###.########",
            "#.###.#..##.#.#....##",
            "#.###.#..#......#.#..",
            "#.###.#..##.#.#.#..##",
            "#.....#......#...##..",
            "#######.###.###.#..#.",
        ];
        let quiet = 4;
        let size = (CODE.len() as i32 + quiet * 2) * scale;
        let surface = cairo::ImageSurface::create(cairo::Format::Rgb24, size, size).unwrap();
        let cr = cairo::Context::new(&surface).unwrap();
        cr.set_source_rgb(1.0, 1.0, 1.0);
        cr.paint().unwrap();
        cr.set_source_rgb(0.0, 0.0, 0.0);
        for (y, row) in CODE.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                if c == '#' {
                    let (x, y) = ((x as i32 + quiet) * scale, (y as i32 + quiet) * scale);
                    cr.rectangle(x as f64, y as f64, scale as f64, scale as f64);
                }
            }
        }
        cr.fill().unwrap();
        drop(cr);
        surface
    }

    #[test]
    fn decodes_rendered_code() {
        assert_eq!(decode(&render(6)).as_deref(), Some("circle-search"));
    }

    #[test]
    fn blank_image_has_no_code() {
        let blank = cairo::ImageSurface::create(cairo::Format::Rgb24, 64, 64).unwrap();
        assert_eq!(decode(&blank), None);
    }
}
