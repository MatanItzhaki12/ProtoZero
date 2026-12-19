//! The boot images: the Proto-Zero logo alone, centered on black, the still screen the
//! bootloader shows while Linux starts.
//!
//! `bootscreens OUT_DIR` writes OUT_DIR/bootlogo-<w>x<h>.bmp for each panel omega-zero runs on,
//! with the 420 wide logo `assets/logo/logos.py` made.

use std::path::{Path, PathBuf};

use omega_ui::UndoFace;
use omega_zero::bootlogo::logo_origin;

const PANELS: [(u32, u32); 3] = [(640, 480), (720, 480), (720, 720)];

const HEADER: usize = 54;

fn main() {
    let Some(out) = std::env::args().nth(1).map(PathBuf::from) else {
        eprintln!("usage: bootscreens OUT_DIR");
        std::process::exit(2);
    };
    let logo_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/logo/proto-zero-logo.png");
    let logo = read_png(&logo_path).expect("read the logo; make it with assets/logo/logos.py");
    for (w, h) in PANELS {
        let mut screen = Screen::black(w, h);
        let (x, y) = logo_origin((w, h), (logo.w, logo.h));
        screen.put(&logo, x, y);
        let path = out.join(format!("bootlogo-{w}x{h}.bmp"));
        std::fs::write(&path, screen.bmp()).expect("write the boot image");
        println!("{}", path.display());
    }
}

struct Screen {
    w: u32,
    h: u32,
    rgb: Vec<[u8; 3]>,
}

impl Screen {
    fn black(w: u32, h: u32) -> Screen {
        Screen {
            w,
            h,
            rgb: vec![[0; 3]; (w * h) as usize],
        }
    }

    /// `face` over the black, its top left at (`x`, `y`), clipped to the screen.
    fn put(&mut self, face: &UndoFace, x: u32, y: u32) {
        for fy in 0..face.h.min(self.h.saturating_sub(y)) {
            for fx in 0..face.w.min(self.w.saturating_sub(x)) {
                let i = ((fy * face.w + fx) * 4) as usize;
                let p = &face.rgba[i..i + 4];
                self.rgb[((y + fy) * self.w + x + fx) as usize] =
                    [p[0], p[1], p[2]].map(|c| over_black(c, p[3]));
            }
        }
    }

    /// The screen as the uncompressed bottom-up 24-bit bmp the bootloader draws.
    fn bmp(&self) -> Vec<u8> {
        let stride = (self.w as usize * 3).next_multiple_of(4);
        let size = HEADER + stride * self.h as usize;
        let mut b = vec![0u8; HEADER];
        b[0..2].copy_from_slice(b"BM");
        b[2..6].copy_from_slice(&(size as u32).to_le_bytes());
        b[10..14].copy_from_slice(&(HEADER as u32).to_le_bytes());
        b[14..18].copy_from_slice(&40u32.to_le_bytes());
        b[18..22].copy_from_slice(&self.w.to_le_bytes());
        b[22..26].copy_from_slice(&self.h.to_le_bytes());
        b[26..28].copy_from_slice(&1u16.to_le_bytes());
        b[28..30].copy_from_slice(&24u16.to_le_bytes());
        b[34..38].copy_from_slice(&((stride * self.h as usize) as u32).to_le_bytes());
        b[38..42].copy_from_slice(&3780u32.to_le_bytes());
        b[42..46].copy_from_slice(&3780u32.to_le_bytes());
        for row in self.rgb.chunks_exact(self.w as usize).rev() {
            let start = b.len();
            for [r, g, bl] in row {
                b.extend_from_slice(&[*bl, *g, *r]);
            }
            b.resize(start + stride, 0);
        }
        b
    }
}

/// One channel of a pixel `alpha` opaque, laid over black.
fn over_black(c: u8, alpha: u8) -> u8 {
    ((c as u32 * alpha as u32 + 127) / 255) as u8
}

/// A png as four bytes a pixel, top row first.
fn read_png(path: &Path) -> Option<UndoFace> {
    let file = std::fs::File::open(path).ok()?;
    let mut dec = png::Decoder::new(std::io::BufReader::new(file));
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = dec.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    if info.color_type != png::ColorType::Rgba {
        return None;
    }
    buf.truncate(info.buffer_size());
    Some(UndoFace {
        rgba: buf,
        w: info.width,
        h: info.height,
    })
}
