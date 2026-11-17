// [LAYER: PLUMBING]
//! Zero-dependency ISO/IEC 18004 Byte-mode QR Code SVG encoder (Versions 1–14, ECC-M).
//!
//! Stateless leaf utility with zero imports from domain, core, infrastructure, or UI.

struct VersionSpec {
    version: u8,
    max_bytes: usize,
    ecc_per_block: usize,
    blocks_g1: usize,
    data_g1: usize,
    blocks_g2: usize,
    data_g2: usize,
    align_centers: &'static [usize],
}

const VERSIONS_M: &[VersionSpec] = &[
    VersionSpec {
        version: 1,
        max_bytes: 14,
        ecc_per_block: 10,
        blocks_g1: 1,
        data_g1: 16,
        blocks_g2: 0,
        data_g2: 0,
        align_centers: &[],
    },
    VersionSpec {
        version: 2,
        max_bytes: 26,
        ecc_per_block: 16,
        blocks_g1: 1,
        data_g1: 28,
        blocks_g2: 0,
        data_g2: 0,
        align_centers: &[6, 18],
    },
    VersionSpec {
        version: 3,
        max_bytes: 42,
        ecc_per_block: 26,
        blocks_g1: 1,
        data_g1: 44,
        blocks_g2: 0,
        data_g2: 0,
        align_centers: &[6, 22],
    },
    VersionSpec {
        version: 4,
        max_bytes: 62,
        ecc_per_block: 18,
        blocks_g1: 2,
        data_g1: 32,
        blocks_g2: 0,
        data_g2: 0,
        align_centers: &[6, 26],
    },
    VersionSpec {
        version: 5,
        max_bytes: 84,
        ecc_per_block: 24,
        blocks_g1: 2,
        data_g1: 43,
        blocks_g2: 0,
        data_g2: 0,
        align_centers: &[6, 30],
    },
    VersionSpec {
        version: 6,
        max_bytes: 106,
        ecc_per_block: 16,
        blocks_g1: 4,
        data_g1: 27,
        blocks_g2: 0,
        data_g2: 0,
        align_centers: &[6, 34],
    },
    VersionSpec {
        version: 7,
        max_bytes: 122,
        ecc_per_block: 18,
        blocks_g1: 4,
        data_g1: 31,
        blocks_g2: 0,
        data_g2: 0,
        align_centers: &[6, 22, 38],
    },
    VersionSpec {
        version: 8,
        max_bytes: 152,
        ecc_per_block: 22,
        blocks_g1: 2,
        data_g1: 38,
        blocks_g2: 2,
        data_g2: 39,
        align_centers: &[6, 24, 42],
    },
    VersionSpec {
        version: 9,
        max_bytes: 180,
        ecc_per_block: 22,
        blocks_g1: 3,
        data_g1: 36,
        blocks_g2: 2,
        data_g2: 37,
        align_centers: &[6, 26, 46],
    },
    VersionSpec {
        version: 10,
        max_bytes: 213,
        ecc_per_block: 26,
        blocks_g1: 4,
        data_g1: 43,
        blocks_g2: 1,
        data_g2: 44,
        align_centers: &[6, 28, 50],
    },
    VersionSpec {
        version: 11,
        max_bytes: 248,
        ecc_per_block: 30,
        blocks_g1: 4,
        data_g1: 50,
        blocks_g2: 1,
        data_g2: 51,
        align_centers: &[6, 30, 54],
    },
    VersionSpec {
        version: 12,
        max_bytes: 287,
        ecc_per_block: 22,
        blocks_g1: 6,
        data_g1: 36,
        blocks_g2: 2,
        data_g2: 37,
        align_centers: &[6, 32, 58],
    },
    VersionSpec {
        version: 13,
        max_bytes: 328,
        ecc_per_block: 22,
        blocks_g1: 8,
        data_g1: 37,
        blocks_g2: 1,
        data_g2: 38,
        align_centers: &[6, 34, 62],
    },
    VersionSpec {
        version: 14,
        max_bytes: 361,
        ecc_per_block: 24,
        blocks_g1: 4,
        data_g1: 40,
        blocks_g2: 5,
        data_g2: 41,
        align_centers: &[6, 26, 46, 66],
    },
];

fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut res = 0u8;
    for _ in 0..8 {
        if (b & 1) != 0 {
            res ^= a;
        }
        let hi = (a & 0x80) != 0;
        a <<= 1;
        if hi {
            a ^= 0x1D;
        }
        b >>= 1;
    }
    res
}

fn rs_generator(degree: usize) -> Vec<u8> {
    let mut gen = vec![0u8; degree];
    gen[degree - 1] = 1;
    let mut root = 1u8;
    for _ in 0..degree {
        for j in 0..degree {
            gen[j] = gf_mul(gen[j], root);
            if j + 1 < degree {
                gen[j] ^= gen[j + 1];
            }
        }
        root = gf_mul(root, 2);
    }
    gen
}

fn rs_remainder(data: &[u8], gen: &[u8]) -> Vec<u8> {
    let mut rem = vec![0u8; gen.len()];
    for &b in data {
        let factor = b ^ rem[0];
        rem.rotate_left(1);
        rem[gen.len() - 1] = 0;
        for (r, &g) in rem.iter_mut().zip(gen.iter()) {
            *r ^= gf_mul(g, factor);
        }
    }
    rem
}

fn push_bits(buf: &mut Vec<u8>, bit_pos: &mut usize, val: u32, len: usize) {
    for i in (0..len).rev() {
        let bit = ((val >> i) & 1) as u8;
        let byte_idx = *bit_pos / 8;
        let shift = 7 - (*bit_pos % 8);
        if byte_idx >= buf.len() {
            buf.push(0);
        }
        if bit != 0 {
            buf[byte_idx] |= 1 << shift;
        }
        *bit_pos += 1;
    }
}

fn build_codewords(payload: &[u8], spec: &VersionSpec) -> Vec<u8> {
    let total_data = spec.blocks_g1 * spec.data_g1 + spec.blocks_g2 * spec.data_g2;
    let mut raw = Vec::with_capacity(total_data);
    let mut bit_pos = 0usize;

    let char_count_bits = if spec.version <= 9 { 8 } else { 16 };
    push_bits(&mut raw, &mut bit_pos, 0b0100, 4);
    push_bits(
        &mut raw,
        &mut bit_pos,
        payload.len() as u32,
        char_count_bits,
    );
    for &b in payload {
        push_bits(&mut raw, &mut bit_pos, u32::from(b), 8);
    }

    let capacity_bits = total_data * 8;
    let term_bits = capacity_bits.saturating_sub(bit_pos).min(4);
    push_bits(&mut raw, &mut bit_pos, 0, term_bits);
    let rem_bits = (8 - (bit_pos % 8)) % 8;
    push_bits(&mut raw, &mut bit_pos, 0, rem_bits);

    let mut pad_toggle = false;
    while raw.len() < total_data {
        raw.push(if pad_toggle { 0x11 } else { 0xEC });
        pad_toggle = !pad_toggle;
    }

    let gen = rs_generator(spec.ecc_per_block);
    let mut data_blocks: Vec<&[u8]> = Vec::new();
    let mut ecc_blocks: Vec<Vec<u8>> = Vec::new();
    let mut offset = 0usize;

    for _ in 0..spec.blocks_g1 {
        let slice = &raw[offset..offset + spec.data_g1];
        offset += spec.data_g1;
        ecc_blocks.push(rs_remainder(slice, &gen));
        data_blocks.push(slice);
    }
    for _ in 0..spec.blocks_g2 {
        let slice = &raw[offset..offset + spec.data_g2];
        offset += spec.data_g2;
        ecc_blocks.push(rs_remainder(slice, &gen));
        data_blocks.push(slice);
    }

    let max_data_len = spec.data_g1.max(spec.data_g2);
    let mut interleaved = Vec::with_capacity(total_data + ecc_blocks.len() * spec.ecc_per_block);
    for i in 0..max_data_len {
        for blk in &data_blocks {
            if let Some(&b) = blk.get(i) {
                interleaved.push(b);
            }
        }
    }
    for i in 0..spec.ecc_per_block {
        for ecc in &ecc_blocks {
            interleaved.push(ecc[i]);
        }
    }
    interleaved
}

struct QrGrid {
    size: usize,
    modules: Vec<bool>,
    is_func: Vec<bool>,
}

impl QrGrid {
    fn new(size: usize) -> Self {
        Self {
            size,
            modules: vec![false; size * size],
            is_func: vec![false; size * size],
        }
    }

    fn set_func(&mut self, x: usize, y: usize, dark: bool) {
        let idx = y * self.size + x;
        self.modules[idx] = dark;
        self.is_func[idx] = true;
    }

    fn get(&self, x: usize, y: usize) -> bool {
        self.modules[y * self.size + x]
    }

    fn draw_finder(&mut self, cx: isize, cy: isize) {
        for dy in -4..=4 {
            for dx in -4..=4 {
                let x = cx + dx;
                let y = cy + dy;
                if x >= 0 && y >= 0 && (x as usize) < self.size && (y as usize) < self.size {
                    let dist = dx.abs().max(dy.abs());
                    let dark = dist != 2 && dist != 4;
                    self.set_func(x as usize, y as usize, dark);
                }
            }
        }
    }

    fn draw_alignment(&mut self, cx: usize, cy: usize) {
        for dy in -2isize..=2 {
            for dx in -2isize..=2 {
                let dist = dx.abs().max(dy.abs());
                self.set_func(
                    (cx as isize + dx) as usize,
                    (cy as isize + dy) as usize,
                    dist != 1,
                );
            }
        }
    }

    fn draw_function_patterns(&mut self, spec: &VersionSpec) {
        let s = self.size as isize;
        self.draw_finder(3, 3);
        self.draw_finder(s - 4, 3);
        self.draw_finder(3, s - 4);

        for i in 8..self.size - 8 {
            let dark = i % 2 == 0;
            self.set_func(i, 6, dark);
            self.set_func(6, i, dark);
        }

        let centers = spec.align_centers;
        for (i, &y) in centers.iter().enumerate() {
            for (j, &x) in centers.iter().enumerate() {
                let corner = (i == 0 && (j == 0 || j == centers.len() - 1))
                    || (i == centers.len() - 1 && j == 0);
                if !corner {
                    self.draw_alignment(x, y);
                }
            }
        }

        // Format placeholders + dark module
        for i in 0..9 {
            if i != 6 {
                self.set_func(8, i, false);
                self.set_func(i, 8, false);
            }
        }
        for i in 0..8 {
            self.set_func(self.size - 1 - i, 8, false);
            self.set_func(8, self.size - 1 - i, false);
        }
        self.set_func(8, self.size - 8, true);

        if spec.version >= 7 {
            let mut rem = u32::from(spec.version);
            for _ in 0..12 {
                rem = (rem << 1) ^ ((rem >> 11) * 0x1F25);
            }
            let bits = (u32::from(spec.version) << 12) | rem;
            for i in 0..18 {
                let dark = ((bits >> i) & 1) != 0;
                let a = self.size - 11 + (i % 3);
                let b = i / 3;
                self.set_func(a, b, dark);
                self.set_func(b, a, dark);
            }
        }
    }

    fn draw_codewords(&mut self, codewords: &[u8]) {
        let mut bit_idx = 0usize;
        let total_bits = codewords.len() * 8;
        let mut upward = true;
        let mut right = self.size as isize - 1;
        while right >= 1 {
            if right == 6 {
                right = 5;
            }
            for step in 0..self.size {
                let y = if upward { self.size - 1 - step } else { step };
                for dx in 0..=1 {
                    let x = (right - dx) as usize;
                    let idx = y * self.size + x;
                    if !self.is_func[idx] {
                        let dark = if bit_idx < total_bits {
                            ((codewords[bit_idx / 8] >> (7 - (bit_idx % 8))) & 1) != 0
                        } else {
                            false
                        };
                        self.modules[idx] = dark;
                        bit_idx += 1;
                    }
                }
            }
            upward = !upward;
            right -= 2;
        }
    }

    fn apply_mask(&mut self, mask: u8) {
        for y in 0..self.size {
            for x in 0..self.size {
                let idx = y * self.size + x;
                if !self.is_func[idx] {
                    let invert = match mask {
                        0 => (x + y).is_multiple_of(2),
                        1 => y.is_multiple_of(2),
                        2 => x.is_multiple_of(3),
                        3 => (x + y).is_multiple_of(3),
                        4 => (x / 3 + y / 2).is_multiple_of(2),
                        5 => (x * y) % 2 + (x * y) % 3 == 0,
                        6 => ((x * y) % 2 + (x * y) % 3).is_multiple_of(2),
                        _ => ((x + y) % 2 + (x * y) % 3).is_multiple_of(2),
                    };
                    if invert {
                        self.modules[idx] = !self.modules[idx];
                    }
                }
            }
        }
    }

    fn draw_format_bits(&mut self, mask: u8) {
        // ECC Level M = 0b00
        let data = u32::from(mask);
        let mut rem = data;
        for _ in 0..10 {
            rem = (rem << 1) ^ ((rem >> 9) * 0x537);
        }
        let bits = ((data << 10) | rem) ^ 0x5412;

        for i in 0..=5 {
            self.set_func(8, i, ((bits >> i) & 1) != 0);
        }
        self.set_func(8, 7, ((bits >> 6) & 1) != 0);
        self.set_func(8, 8, ((bits >> 7) & 1) != 0);
        self.set_func(7, 8, ((bits >> 8) & 1) != 0);
        for i in 9..15 {
            self.set_func(14 - i, 8, ((bits >> i) & 1) != 0);
        }
        for i in 0..8 {
            self.set_func(self.size - 1 - i, 8, ((bits >> i) & 1) != 0);
        }
        for i in 8..15 {
            self.set_func(8, self.size - 15 + i, ((bits >> i) & 1) != 0);
        }
        self.set_func(8, self.size - 8, true);
    }

    fn penalty_score(&self) -> usize {
        let mut penalty = 0usize;
        for y in 0..self.size {
            let mut run_len = 1usize;
            for x in 1..self.size {
                if self.get(x, y) == self.get(x - 1, y) {
                    run_len += 1;
                    if run_len == 5 {
                        penalty += 3;
                    } else if run_len > 5 {
                        penalty += 1;
                    }
                } else {
                    run_len = 1;
                }
            }
        }
        for x in 0..self.size {
            let mut run_len = 1usize;
            for y in 1..self.size {
                if self.get(x, y) == self.get(x, y - 1) {
                    run_len += 1;
                    if run_len == 5 {
                        penalty += 3;
                    } else if run_len > 5 {
                        penalty += 1;
                    }
                } else {
                    run_len = 1;
                }
            }
        }
        for y in 0..self.size - 1 {
            for x in 0..self.size - 1 {
                let c = self.get(x, y);
                if c == self.get(x + 1, y) && c == self.get(x, y + 1) && c == self.get(x + 1, y + 1)
                {
                    penalty += 3;
                }
            }
        }
        // Rule 3: 1:1:3:1:1 ratio preceded or followed by 4 light modules in rows and columns
        const FINDER_TAIL: [bool; 11] = [
            true, false, true, true, true, false, true, false, false, false, false,
        ];
        const FINDER_LEAD: [bool; 11] = [
            false, false, false, false, true, false, true, true, true, false, true,
        ];
        if self.size >= 11 {
            for y in 0..self.size {
                for x in 0..=self.size - 11 {
                    let match_tail = (0..11).all(|k| self.get(x + k, y) == FINDER_TAIL[k]);
                    let match_lead = (0..11).all(|k| self.get(x + k, y) == FINDER_LEAD[k]);
                    if match_tail || match_lead {
                        penalty += 40;
                    }
                }
            }
            for x in 0..self.size {
                for y in 0..=self.size - 11 {
                    let match_tail = (0..11).all(|k| self.get(x, y + k) == FINDER_TAIL[k]);
                    let match_lead = (0..11).all(|k| self.get(x, y + k) == FINDER_LEAD[k]);
                    if match_tail || match_lead {
                        penalty += 40;
                    }
                }
            }
        }
        // Rule 4: Proportion of dark modules relative to 50% in 5% increments
        let dark = self.modules.iter().filter(|&&m| m).count();
        let total = self.size * self.size;
        let k = (dark * 20).abs_diff(total * 10) / total;
        penalty += k * 10;
        penalty
    }
}

/// Encodes `text` as a scannable ISO/IEC 18004 QR Code matrix (`size`, `modules`).
pub fn encode_qr_matrix(text: &str) -> Option<(usize, Vec<bool>)> {
    let bytes = text.as_bytes();
    let spec = VERSIONS_M.iter().find(|v| bytes.len() <= v.max_bytes)?;
    let size = usize::from(spec.version) * 4 + 17;
    let codewords = build_codewords(bytes, spec);

    let mut base = QrGrid::new(size);
    base.draw_function_patterns(spec);
    base.draw_codewords(&codewords);

    let mut best_mask = 0u8;
    let mut best_score = usize::MAX;
    let mut best_modules = Vec::new();

    for mask in 0..8u8 {
        let mut trial = QrGrid {
            size: base.size,
            modules: base.modules.clone(),
            is_func: base.is_func.clone(),
        };
        trial.apply_mask(mask);
        trial.draw_format_bits(mask);
        let score = trial.penalty_score();
        if score < best_score {
            best_score = score;
            best_mask = mask;
            best_modules = trial.modules;
        }
    }
    let _ = best_mask;
    Some((size, best_modules))
}

/// Renders a crisp, high-contrast white-padded SVG QR code for `text`.
pub fn render_qr_svg(text: &str, px_size: u32) -> String {
    let clamped_px = px_size.clamp(64, 1024);
    let Some((size, modules)) = encode_qr_matrix(text) else {
        return format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{clamped_px}\" height=\"{clamped_px}\" viewBox=\"0 0 24 24\"><rect width=\"24\" height=\"24\" fill=\"#fff\"/><text x=\"12\" y=\"13\" font-size=\"4\" text-anchor=\"middle\" fill=\"#111\">URL</text></svg>"
        );
    };
    let quiet = 4usize;
    let total = size + quiet * 2;
    let mut path = String::with_capacity(modules.len() * 6);
    for y in 0..size {
        for x in 0..size {
            if modules[y * size + x] {
                use std::fmt::Write;
                let _ = write!(path, "M{} {}h1v1h-1z", x + quiet, y + quiet);
            }
        }
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{clamped_px}\" height=\"{clamped_px}\" viewBox=\"0 0 {total} {total}\" shape-rendering=\"crispEdges\" role=\"img\" aria-label=\"QR code\"><rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/><path d=\"{path}\" fill=\"#09090b\"/></svg>"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qr_matrix_has_finder_patterns_and_valid_svg() {
        let (size, modules) = encode_qr_matrix("https://instagram.com/aurora").unwrap();
        assert_eq!(size, 29); // Version 3 for 28-byte payload
                              // Top-left finder corners must be dark
        assert!(modules[0]);
        assert!(modules[6]);
        assert!(modules[6 * size]);
        // Quiet center of top-left finder (3, 3) is dark
        assert!(modules[3 * size + 3]);

        let svg = render_qr_svg("https://instagram.com/aurora", 220);
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains("shape-rendering=\"crispEdges\""));
        assert!(svg.contains("viewBox=\"0 0 37 37\""));
        assert!(svg.contains("<path d=\"M"));

        // Long 240-byte URL fits in Version 11 ECC-M (up to 248 bytes)
        let long_url = format!("https://example.com/{}", "a".repeat(220));
        let (long_size, _) = encode_qr_matrix(&long_url).unwrap();
        assert_eq!(long_size, 61);

        // Penalty Rules 3 (1:1:3:1:1 finder-like sequence) and 4 (dark/light balance)
        let mut grid = QrGrid::new(21);
        assert_eq!(grid.penalty_score(), 2098); // Empty 21x21: Rules 1, 2, and 0% dark (Rule 4 = 100)
        let seq = [
            true, false, true, true, true, false, true, false, false, false, false,
        ];
        for (x, &bit) in seq.iter().enumerate() {
            grid.modules[x] = bit;
        }
        let mut dark_grid = QrGrid::new(21);
        for (x, &bit) in [
            true, true, true, true, true, false, false, false, false, false, false,
        ]
        .iter()
        .enumerate()
        {
            dark_grid.modules[x] = bit;
        }
        assert!(grid.penalty_score() >= 40);
        // Flip an all-light grid halfway dark: Rule 4 penalty drops sharply near 50%
        let mut half = QrGrid::new(21);
        for (i, cell) in half.modules.iter_mut().enumerate() {
            *cell = i % 2 == 0;
        }
        assert_eq!(half.penalty_score(), 0);
    }
}
