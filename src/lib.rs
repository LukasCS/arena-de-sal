//! Arena de Sal: a falling-sand simulation of the Atacama salt flats.
//!
//! The whole world is a grid of cells. Each cell holds one material. Every step, each cell looks at its
//! neighbours and moves or reacts. There is no heap allocation and no dependency: the world lives in one
//! static block of memory, and JavaScript reads the finished picture straight out of that memory.

pub const W: usize = 240;
pub const H: usize = 150;
const N: usize = W * H;

pub const EMPTY: u8 = 0;
pub const SAND: u8 = 1;
pub const WATER: u8 = 2;
pub const SALT: u8 = 3;
pub const STONE: u8 = 4;
pub const FIRE: u8 = 5;
pub const PLANT: u8 = 6;
pub const OIL: u8 = 7;
pub const STEAM: u8 = 8;
pub const LAVA: u8 = 9;
pub const BRINE: u8 = 10;
pub const MATERIALS: usize = 11;

const NEIGHBOURS: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

pub struct World {
    mat: [u8; N],
    /// Extra byte per cell: remaining life of fire, age of steam.
    aux: [u8; N],
    /// A fixed random tint per grain, so that sand looks like sand and not like a flat colour.
    shade: [u8; N],
    /// The frame in which the cell last moved. A cell moves at most once per frame.
    stamp: [u8; N],
    pixels: [u32; N],
    frame: u8,
    rng: u32,
    sun: bool,
}

fn is_liquid(m: u8) -> bool {
    matches!(m, WATER | OIL | BRINE | LAVA)
}

fn is_gas(m: u8) -> bool {
    matches!(m, STEAM | FIRE)
}

/// Heavier materials sink through lighter ones.
fn density(m: u8) -> u8 {
    match m {
        EMPTY => 0,
        STEAM | FIRE => 1,
        OIL => 2,
        WATER => 3,
        BRINE => 4,
        SAND | SALT => 6,
        LAVA => 7,
        _ => 255,
    }
}

/// May a cell of material `m` take the place of a cell of material `t`?
fn displaces(m: u8, t: u8) -> bool {
    if t == EMPTY {
        return true;
    }
    (is_liquid(t) || is_gas(t)) && density(t) < density(m)
}

impl World {
    pub const fn new() -> World {
        World {
            mat: [EMPTY; N],
            aux: [0; N],
            shade: [0; N],
            stamp: [0; N],
            pixels: [0; N],
            frame: 0,
            // All zero on purpose: a zeroed static costs no bytes in the WebAssembly file.
            rng: 0,
            sun: false,
        }
    }

    pub fn seed(&mut self, seed: u32) {
        self.rng = if seed == 0 { 0x9E37_79B9 } else { seed };
    }

    pub fn set_sun(&mut self, on: bool) {
        self.sun = on;
    }

    /// Xorshift: small, fast, and the same numbers for the same seed in every browser.
    fn rand(&mut self) -> u32 {
        let mut x = if self.rng == 0 { 0x9E37_79B9 } else { self.rng };
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x
    }

    fn chance(&mut self, one_in: u32) -> bool {
        self.rand() % one_in == 0
    }

    fn inside(x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as usize) < W && (y as usize) < H
    }

    /// The material at a place. Everything outside the grid counts as stone, so the edges are walls.
    pub fn get(&self, x: i32, y: i32) -> u8 {
        if Self::inside(x, y) {
            self.mat[y as usize * W + x as usize]
        } else {
            STONE
        }
    }

    pub fn set(&mut self, x: i32, y: i32, m: u8) {
        if !Self::inside(x, y) {
            return;
        }
        let i = y as usize * W + x as usize;
        self.mat[i] = m;
        self.aux[i] = if m == FIRE { 30 + (self.rand() % 40) as u8 } else { 0 };
        self.shade[i] = (self.rand() % 32) as u8;
        self.stamp[i] = self.frame;
    }

    fn swap(&mut self, a: usize, b: usize) {
        self.mat.swap(a, b);
        self.aux.swap(a, b);
        self.shade.swap(a, b);
        self.stamp[a] = self.frame;
        self.stamp[b] = self.frame;
    }

    /// Moves the cell at (x, y) to (tx, ty) when its material may take that place.
    fn try_move(&mut self, x: i32, y: i32, tx: i32, ty: i32) -> bool {
        if !Self::inside(tx, ty) {
            return false;
        }
        let a = y as usize * W + x as usize;
        let b = ty as usize * W + tx as usize;
        let t = self.mat[b];
        if t != EMPTY && self.stamp[b] == self.frame {
            return false;
        }
        if !displaces(self.mat[a], t) {
            return false;
        }
        self.swap(a, b);
        true
    }

    fn touches(&self, x: i32, y: i32, m: u8) -> bool {
        NEIGHBOURS.iter().any(|&(dx, dy)| self.get(x + dx, y + dy) == m)
    }

    /// Turns the first neighbour of material `from` into `to`. Says whether one was found.
    fn turn_neighbour(&mut self, x: i32, y: i32, from: u8, to: u8) -> bool {
        for &(dx, dy) in NEIGHBOURS.iter() {
            if self.get(x + dx, y + dy) == from {
                self.set(x + dx, y + dy, to);
                return true;
            }
        }
        false
    }

    pub fn clear(&mut self) {
        self.mat = [EMPTY; N];
        self.aux = [0; N];
        self.stamp = [0; N];
    }

    /// Paints a filled circle. Grains and liquids are sprinkled, solids and the eraser are painted full.
    pub fn paint(&mut self, cx: i32, cy: i32, r: i32, m: u8) {
        let full = matches!(m, EMPTY | STONE | PLANT);
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy > r * r {
                    continue;
                }
                let (x, y) = (cx + dx, cy + dy);
                if !Self::inside(x, y) {
                    continue;
                }
                if full {
                    self.set(x, y, m);
                } else if self.get(x, y) == EMPTY && self.rand() % 10 < 6 {
                    self.set(x, y, m);
                }
            }
        }
    }

    pub fn count(&self, m: u8) -> u32 {
        self.mat.iter().filter(|&&c| c == m).count() as u32
    }

    fn fill(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, m: u8) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.set(x, y, m);
            }
        }
    }

    /// Ready-made places. 0: a salt lake between dunes. 1: a volcano under a rain cloud. Other: empty.
    pub fn scene(&mut self, which: u32) {
        self.clear();
        let (w, h) = (W as i32, H as i32);
        match which {
            0 => {
                // A stone basin with a brine lake, dunes on both sides and reeds on the shore.
                for x in 0..w {
                    let d = (x - w / 2).abs();
                    let floor = h - 6 - (d * d) / 330;
                    self.fill(x, floor.max(h - 40), x, h - 1, STONE);
                }
                self.fill(w / 2 - 55, h - 26, w / 2 + 55, h - 7, BRINE);
                for x in 0..w {
                    let d = (x - w / 2).abs();
                    if d > 70 {
                        let top = h - 42 - ((d - 70) / 3) - ((x * 7) % 5);
                        self.fill(x, top, x, h - 41, SAND);
                    }
                }
                for x in [w / 2 - 68, w / 2 - 64, w / 2 + 63, w / 2 + 67] {
                    self.fill(x, h - 52, x, h - 41, PLANT);
                }
            }
            1 => {
                // A stone cone with a lava chamber, and water held above it by a thin plant shelf.
                for x in 0..w {
                    let d = (x - w / 2).abs();
                    let top = h - 70 + d;
                    if top < h {
                        self.fill(x, top.max(0), x, h - 1, STONE);
                    }
                }
                self.fill(w / 2 - 10, h - 58, w / 2 + 10, h - 12, LAVA);
                self.fill(w / 2 - 3, h - 70, w / 2 + 3, h - 59, LAVA);
                self.fill(w / 2 - 45, 22, w / 2 + 45, 23, PLANT);
                self.fill(w / 2 - 45, 8, w / 2 + 45, 21, WATER);
                self.fill(10, h - 12, 60, h - 1, OIL);
            }
            _ => {}
        }
    }

    fn powder(&mut self, x: i32, y: i32) {
        // A grain sinks through a liquid more slowly than it falls through air.
        if is_liquid(self.get(x, y + 1)) && self.chance(2) {
            return;
        }
        if self.try_move(x, y, x, y + 1) {
            return;
        }
        let dir = if self.chance(2) { 1 } else { -1 };
        if !self.try_move(x, y, x + dir, y + 1) {
            self.try_move(x, y, x - dir, y + 1);
        }
    }

    fn liquid(&mut self, x: i32, y: i32, reach: i32) {
        if self.try_move(x, y, x, y + 1) {
            return;
        }
        let dir = if self.chance(2) { 1 } else { -1 };
        if self.try_move(x, y, x + dir, y + 1) || self.try_move(x, y, x - dir, y + 1) {
            return;
        }
        // Flow sideways as far as the way is free, up to `reach` cells.
        let m = self.get(x, y);
        for d in [dir, -dir] {
            let mut far = 0;
            for i in 1..=reach {
                let t = self.get(x + d * i, y);
                if t == EMPTY || (is_gas(t) && displaces(m, t)) {
                    far = i;
                } else {
                    break;
                }
            }
            if far > 0 && self.try_move(x, y, x + d * far, y) {
                return;
            }
        }
        // A heavier liquid next to a lighter one changes place with it, so that layers settle flat.
        let side = self.get(x + dir, y);
        if is_liquid(side) && density(side) < density(m) && self.chance(4) {
            self.try_move(x, y, x + dir, y);
        }
    }

    fn update(&mut self, x: i32, y: i32) {
        let i = y as usize * W + x as usize;
        match self.mat[i] {
            SAND => self.powder(x, y),
            SALT => {
                // Salt dissolves: the water cell becomes brine and the grain is gone.
                if self.touches(x, y, WATER) && self.chance(10) {
                    self.turn_neighbour(x, y, WATER, BRINE);
                    self.set(x, y, EMPTY);
                    return;
                }
                self.powder(x, y);
            }
            WATER => {
                if self.touches(x, y, FIRE) && self.chance(3) {
                    self.turn_neighbour(x, y, FIRE, EMPTY);
                    self.set(x, y, STEAM);
                    return;
                }
                self.liquid(x, y, 5);
            }
            BRINE => {
                // Heat boils the water away and leaves the salt behind.
                let hot = self.touches(x, y, FIRE) || self.touches(x, y, LAVA);
                // The desert sun does the same to the surface of a lake, only much more slowly.
                let sunny = self.sun && self.get(x, y - 1) == EMPTY && self.chance(900);
                if (hot && self.chance(4)) || sunny {
                    self.set(x, y, SALT);
                    if self.get(x, y - 1) == EMPTY {
                        self.set(x, y - 1, STEAM);
                    }
                    return;
                }
                self.liquid(x, y, 4);
            }
            OIL => {
                if self.touches(x, y, LAVA) {
                    self.set(x, y, FIRE);
                    return;
                }
                self.liquid(x, y, 3);
            }
            LAVA => {
                if self.turn_neighbour(x, y, WATER, STEAM) {
                    self.set(x, y, STONE);
                    return;
                }
                if self.chance(3) {
                    self.turn_neighbour(x, y, PLANT, FIRE);
                }
                if self.chance(3) {
                    self.liquid(x, y, 1);
                }
            }
            PLANT => {
                // A plant drinks fresh water and grows into its place. Salt water kills it.
                if self.touches(x, y, WATER) && self.chance(35) {
                    self.turn_neighbour(x, y, WATER, PLANT);
                } else if self.touches(x, y, BRINE) && self.chance(60) {
                    self.set(x, y, EMPTY);
                }
            }
            FIRE => {
                if self.chance(5) {
                    self.turn_neighbour(x, y, PLANT, FIRE);
                }
                if self.chance(2) {
                    self.turn_neighbour(x, y, OIL, FIRE);
                }
                if self.aux[i] == 0 {
                    self.set(x, y, EMPTY);
                    return;
                }
                self.aux[i] -= 1;
                if self.chance(2) {
                    let dx = (self.rand() % 3) as i32 - 1;
                    if self.get(x + dx, y - 1) == EMPTY {
                        self.try_move(x, y, x + dx, y - 1);
                    }
                }
            }
            STEAM => {
                // Steam rises, drifts, and after a while falls back as fresh water: the salt stays below.
                self.aux[i] = self.aux[i].saturating_add(1);
                if self.aux[i] > 240 || self.chance(400) {
                    self.set(x, y, WATER);
                    return;
                }
                let dx = (self.rand() % 3) as i32 - 1;
                if self.get(x + dx, y - 1) == EMPTY && self.try_move(x, y, x + dx, y - 1) {
                    return;
                }
                let d = if self.chance(2) { 1 } else { -1 };
                if self.get(x + d, y) == EMPTY {
                    self.try_move(x, y, x + d, y);
                }
            }
            _ => {}
        }
    }

    /// One tick of the world. Rows are walked from the floor upwards so that a falling column moves as one.
    pub fn step(&mut self) {
        self.frame = self.frame.wrapping_add(1);
        let left_to_right = self.frame & 1 == 0;
        for y in (0..H as i32).rev() {
            for k in 0..W as i32 {
                let x = if left_to_right { k } else { W as i32 - 1 - k };
                let i = y as usize * W + x as usize;
                if self.mat[i] == EMPTY || self.mat[i] == STONE || self.stamp[i] == self.frame {
                    continue;
                }
                self.update(x, y);
            }
        }
    }

    /// Writes the picture. One 32-bit number per cell, bytes in the order red, green, blue, alpha.
    pub fn render(&mut self) {
        for i in 0..N {
            let s = self.shade[i] as i32 - 16;
            let (r, g, b, k) = match self.mat[i] {
                SAND => (214, 178, 110, 2),
                WATER => (52, 120, 214, 1),
                SALT => (236, 236, 242, 1),
                STONE => (96, 92, 104, 1),
                PLANT => (64, 158, 72, 2),
                OIL => (74, 52, 40, 1),
                STEAM => (190, 204, 220, 1),
                BRINE => (88, 176, 190, 1),
                FIRE => {
                    let life = self.aux[i] as i32;
                    (255, 90 + life * 2, 20, 2)
                }
                LAVA => (232, 84 + ((self.frame as i32 + s * 9) & 31), 24, 1),
                _ => (20, 17, 28, 0),
            };
            let c = |v: i32| (v + s * k).clamp(0, 255) as u32;
            self.pixels[i] = 0xFF00_0000 | (c(b) << 16) | (c(g) << 8) | c(r);
        }
    }

    pub fn pixels(&self) -> *const u32 {
        self.pixels.as_ptr()
    }
}

// ---- The door to JavaScript. One world, kept in static memory. ----

static mut WORLD: World = World::new();

fn world() -> &'static mut World {
    // WebAssembly in the browser runs on one thread, and these functions are its only callers.
    unsafe { &mut *(&raw mut WORLD) }
}

#[no_mangle]
pub extern "C" fn width() -> u32 {
    W as u32
}

#[no_mangle]
pub extern "C" fn height() -> u32 {
    H as u32
}

#[no_mangle]
pub extern "C" fn init(seed: u32) {
    world().seed(seed);
    world().set_sun(true);
    world().render();
}

#[no_mangle]
pub extern "C" fn pixels_ptr() -> *const u32 {
    world().pixels()
}

#[no_mangle]
pub extern "C" fn step(times: u32) {
    for _ in 0..times.min(8) {
        world().step();
    }
    world().render();
}

#[no_mangle]
pub extern "C" fn paint(x: i32, y: i32, radius: i32, material: u32) {
    if (material as usize) < MATERIALS {
        world().paint(x, y, radius.clamp(0, 20), material as u8);
    }
}

#[no_mangle]
pub extern "C" fn scene(which: u32) {
    world().scene(which);
    world().render();
}

#[no_mangle]
pub extern "C" fn set_sun(on: u32) {
    world().set_sun(on != 0);
}

#[no_mangle]
pub extern "C" fn count(material: u32) -> u32 {
    if (material as usize) < MATERIALS {
        world().count(material as u8)
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new_world() -> Box<World> {
        let mut w = Box::new(World::new());
        w.set_sun(false);
        w
    }

    const FLOOR: i32 = H as i32 - 1;

    #[test]
    fn a_grain_of_sand_falls_to_the_floor() {
        let mut w = new_world();
        w.set(10, 0, SAND);
        for _ in 0..H + 5 {
            w.step();
        }
        assert_eq!(w.get(10, FLOOR), SAND);
        assert_eq!(w.count(SAND), 1);
    }

    #[test]
    fn sand_and_stone_are_never_lost_or_made() {
        let mut w = new_world();
        w.paint(60, 30, 15, SAND);
        w.paint(120, 100, 12, STONE);
        w.paint(120, 40, 10, SAND);
        let (sand, stone) = (w.count(SAND), w.count(STONE));
        assert!(sand > 100);
        for _ in 0..400 {
            w.step();
        }
        assert_eq!(w.count(SAND), sand);
        assert_eq!(w.count(STONE), stone);
    }

    #[test]
    fn water_on_lava_makes_stone_and_steam() {
        let mut w = new_world();
        w.set(5, FLOOR, LAVA);
        w.set(5, FLOOR - 1, WATER);
        w.step();
        w.step();
        assert_eq!(w.get(5, FLOOR), STONE);
        assert_eq!(w.count(LAVA), 0);
        assert_eq!(w.count(WATER), 0);
        assert_eq!(w.count(STEAM), 1);
    }

    #[test]
    fn salt_dissolves_in_water_and_makes_brine() {
        let mut w = new_world();
        w.fill(0, FLOOR - 3, 20, FLOOR, WATER);
        w.set(10, FLOOR - 4, SALT);
        for _ in 0..300 {
            w.step();
        }
        assert_eq!(w.count(SALT), 0);
        assert_eq!(w.count(BRINE), 1);
    }

    #[test]
    fn oil_floats_on_water() {
        let mut w = new_world();
        // A tube one cell wide: oil below, water above.
        w.fill(4, FLOOR - 5, 4, FLOOR, STONE);
        w.fill(6, FLOOR - 5, 6, FLOOR, STONE);
        w.set(5, FLOOR, OIL);
        w.set(5, FLOOR - 1, WATER);
        for _ in 0..20 {
            w.step();
        }
        assert_eq!(w.get(5, FLOOR), WATER);
        assert_eq!(w.get(5, FLOOR - 1), OIL);
    }

    #[test]
    fn fire_boils_brine_and_leaves_the_salt() {
        let mut w = new_world();
        w.fill(4, FLOOR - 2, 4, FLOOR, STONE);
        w.fill(6, FLOOR - 2, 6, FLOOR, STONE);
        w.set(5, FLOOR, BRINE);
        for _ in 0..200 {
            if w.get(5, FLOOR) != BRINE {
                break;
            }
            w.set(5, FLOOR - 1, FIRE);
            w.step();
        }
        assert_eq!(w.get(5, FLOOR), SALT);
    }

    #[test]
    fn the_same_seed_gives_the_same_world() {
        let run = || {
            let mut w = new_world();
            w.seed(1234);
            w.scene(1);
            for _ in 0..120 {
                w.step();
            }
            (0..MATERIALS as u8).map(|m| w.count(m)).collect::<Vec<_>>()
        };
        assert_eq!(run(), run());
    }
}
