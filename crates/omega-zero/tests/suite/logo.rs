//! The logos made from branding/proto-zero-logo.png by assets/logo/logos.py: the boot images on
//! the card are the logo alone in the middle, as it is now, and the README's and the site's are
//! one drawing at three sizes.

use std::path::{Path, PathBuf};

use omega_zero::bootlogo::{face, logo_origin};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

struct Png {
    w: u32,
    h: u32,
    rgba: Vec<u8>,
}

fn png(path: &Path) -> Png {
    let file = std::fs::File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut dec = png::Decoder::new(std::io::BufReader::new(file));
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = dec.read_info().unwrap();
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).unwrap();
    assert_eq!(
        info.color_type,
        png::ColorType::Rgba,
        "{} is not RGBA",
        path.display()
    );
    buf.truncate(info.buffer_size());
    Png {
        w: info.width,
        h: info.height,
        rgba: buf,
    }
}

fn logo() -> Png {
    png(&repo().join("assets/logo/proto-zero-logo.png"))
}

#[test]
fn the_master_is_in_branding() {
    let master = repo().join("branding/proto-zero-logo.png");
    let file = std::fs::File::open(&master).expect("branding/proto-zero-logo.png is missing");
    let info = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .unwrap()
        .info()
        .clone();
    assert!(
        info.width >= 1000,
        "the master is too small to make the logos from"
    );
}

#[test]
fn each_boot_image_is_the_logo_alone_in_the_middle() {
    let logo = logo();
    for (w, h) in [(640u32, 480u32), (720, 480), (720, 720)] {
        let path = repo().join(format!("card/System/bootlogo-{w}x{h}.bmp"));
        let screen = face(&std::fs::read(&path).unwrap()).expect("a 24-bit bmp");
        assert_eq!((screen.w, screen.h), (w, h));
        let (left, top) = logo_origin((w, h), (logo.w, logo.h));
        assert_eq!((left, top), ((w - logo.w) / 2, (h - logo.h) / 2));
        for y in 0..h {
            for x in 0..w {
                let s = ((y * w + x) * 4) as usize;
                let shown = &screen.rgba[s..s + 3];
                let inside = (left..left + logo.w).contains(&x) && (top..top + logo.h).contains(&y);
                if !inside {
                    assert_eq!(
                        shown,
                        [0, 0, 0],
                        "{}: something besides the logo at ({x}, {y}); run `task bootlogos`",
                        path.display()
                    );
                    continue;
                }
                let l = (((y - top) * logo.w + x - left) * 4) as usize;
                let a = logo.rgba[l + 3] as u32;
                let want = [0, 1, 2].map(|c| ((logo.rgba[l + c] as u32 * a + 127) / 255) as u8);
                assert_eq!(
                    shown,
                    want,
                    "{}: not the logo at ({x}, {y}); run `task logos` and `task bootlogos`",
                    path.display()
                );
            }
        }
    }
}

#[test]
fn the_readme_and_site_logos_are_one_drawing_at_three_sizes() {
    let sizes: Vec<(u32, u32)> = [
        "proto-zero-logo@2x.png",
        "proto-zero-logo.png",
        "proto-zero-logo-small.png",
    ]
    .iter()
    .map(|name| {
        let p = png(&repo().join("assets/logo").join(name));
        (p.w, p.h)
    })
    .collect();
    assert_eq!(
        sizes.iter().map(|s| s.0).collect::<Vec<_>>(),
        [840, 420, 324]
    );
    let (w2, h2) = sizes[0];
    for &(w, h) in &sizes[1..] {
        let expect = h2 as f64 * w as f64 / w2 as f64;
        assert!(
            (h as f64 - expect).abs() <= 1.0,
            "{w}x{h} is not {w2}x{h2}'s shape"
        );
    }
    // site/index.html gives the browser the same sizes, so the page doesn't shift as it loads
    let site = std::fs::read_to_string(repo().join("site/index.html")).unwrap();
    for &(w, h) in &sizes[1..] {
        assert!(
            site.contains(&format!("width=\"{w}\" height=\"{h}\"")),
            "site/index.html does not size its {w} wide logo {w}x{h}"
        );
    }
}

#[test]
fn the_icon_is_square_and_see_through_round_the_helmet() {
    let icon = png(&repo().join("assets/logo/proto-zero-icon.png"));
    assert_eq!((icon.w, icon.h), (64, 64));
    assert_eq!(icon.rgba[3], 0, "the icon's corner is not see-through");
    assert!(
        icon.rgba.chunks_exact(4).any(|p| p[3] == 255),
        "the icon is empty"
    );
}
