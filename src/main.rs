use std::{
    io::{self, Stdout, Write},
    panic, thread,
    time::{Duration, Instant},
};

use crossterm::{
    cursor::{Hide, MoveTo, Show},
    event::{self, Event, KeyCode, KeyEvent, KeyModifiers},
    execute, queue,
    style::{Color, Print, ResetColor, SetBackgroundColor, SetForegroundColor},
    terminal::{
        self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode,
        enable_raw_mode,
    },
};
use rand::{Rng, rngs::ThreadRng, seq::SliceRandom};

const FRAME_TIME: Duration = Duration::from_millis(33);
const LAYERS: &[LayerSpec] = &[
    LayerSpec {
        depth: Depth::Near,
        density_percent: 42,
        opacity_percent: 92,
        min_speed: 1,
        max_speed: 2,
        min_length: 8,
        max_length_percent: 72,
    },
    LayerSpec {
        depth: Depth::Middle,
        density_percent: 68,
        opacity_percent: 76,
        min_speed: 2,
        max_speed: 4,
        min_length: 6,
        max_length_percent: 55,
    },
    LayerSpec {
        depth: Depth::Far,
        density_percent: 88,
        opacity_percent: 48,
        min_speed: 4,
        max_speed: 7,
        min_length: 4,
        max_length_percent: 38,
    },
];
const GLYPHS: &[char] = &[
    '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I',
    'J', 'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R', 'S', 'T', 'U', 'V', 'W', 'X', 'Y', 'Z', '+', '-',
    '*', '/', '=', ':', '.', ';', '<', '>', '[', ']', 'ｱ', 'ｲ', 'ｳ', 'ｴ', 'ｵ', 'ｶ', 'ｷ', 'ｸ', 'ｹ',
    'ｺ', 'ｻ', 'ｼ', 'ｽ', 'ｾ', 'ｿ', 'ﾀ', 'ﾁ', 'ﾂ', 'ﾃ', 'ﾄ', 'ﾅ', 'ﾆ', 'ﾇ', 'ﾈ', 'ﾉ', 'ﾊ', 'ﾋ', 'ﾌ',
    'ﾍ', 'ﾎ', 'ﾏ', 'ﾐ', 'ﾑ', 'ﾒ', 'ﾓ', 'ﾔ', 'ﾕ', 'ﾖ', 'ﾗ', 'ﾘ', 'ﾙ', 'ﾚ', 'ﾛ', 'ﾜ', 'ﾝ',
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Depth {
    Near,
    Middle,
    Far,
}

#[derive(Clone, Copy, Debug)]
struct LayerSpec {
    depth: Depth,
    density_percent: u8,
    opacity_percent: u8,
    min_speed: u8,
    max_speed: u8,
    min_length: u16,
    max_length_percent: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Brightness {
    Head,
    Bright,
    Mid,
    Dim,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Cell {
    glyph: char,
    brightness: Brightness,
    depth: Depth,
}

#[derive(Clone, Debug)]
struct Stream {
    x: u16,
    head: i32,
    length: u16,
    speed: u8,
    frame: u8,
    active: bool,
    glyphs: Vec<char>,
}

impl Stream {
    fn new(x: u16, height: u16, spec: LayerSpec, rng: &mut ThreadRng) -> Self {
        let active = rng.gen_range(0..100) < spec.density_percent;
        Self {
            x,
            head: random_start(height, rng),
            length: random_length(height, spec, rng),
            speed: rng.gen_range(spec.min_speed..=spec.max_speed),
            frame: rng.gen_range(0..=spec.max_speed),
            active,
            glyphs: random_glyphs(height, rng),
        }
    }

    fn tick(&mut self, height: u16, spec: LayerSpec, rng: &mut ThreadRng) {
        self.frame += 1;

        if self.frame < self.speed {
            self.mutate_glyphs(rng);
            return;
        }

        self.frame = 0;
        self.head += 1;
        self.mutate_glyphs(rng);

        if self.head - i32::from(self.length) > i32::from(height) {
            self.reset(height, spec, rng);
        }
    }

    fn reset(&mut self, height: u16, spec: LayerSpec, rng: &mut ThreadRng) {
        self.head = random_start(height, rng);
        self.length = random_length(height, spec, rng);
        self.speed = rng.gen_range(spec.min_speed..=spec.max_speed);
        self.active = rng.gen_range(0..100) < spec.density_percent;
        self.glyphs = random_glyphs(height, rng);
    }

    fn mutate_glyphs(&mut self, rng: &mut ThreadRng) {
        if !self.active || self.glyphs.is_empty() {
            return;
        }

        let mutations = (self.glyphs.len() / 12).max(1);
        for _ in 0..mutations {
            let index = rng.gen_range(0..self.glyphs.len());
            self.glyphs[index] = random_glyph(rng);
        }
    }

    fn cell_at(&self, y: u16, spec: LayerSpec) -> Option<Cell> {
        if !self.active {
            return None;
        }

        let distance = self.head - i32::from(y);
        if distance < 0 || distance >= i32::from(self.length) {
            return None;
        }

        let brightness = brightness_for_distance(distance as u16, self.length);
        if !is_visible(self.x, y, self.head, spec, brightness) {
            return None;
        }

        let glyph = self.glyphs[usize::from(y) % self.glyphs.len()];
        Some(Cell {
            glyph,
            brightness,
            depth: spec.depth,
        })
    }
}

#[derive(Debug)]
struct Layer {
    spec: LayerSpec,
    streams: Vec<Stream>,
}

impl Layer {
    fn new(width: u16, height: u16, spec: LayerSpec, rng: &mut ThreadRng) -> Self {
        let streams = (0..width)
            .map(|x| Stream::new(x, height, spec, rng))
            .collect();
        Self { spec, streams }
    }

    fn tick(&mut self, height: u16, rng: &mut ThreadRng) {
        for stream in &mut self.streams {
            stream.tick(height, self.spec, rng);
        }
    }

    fn cell_at(&self, x: u16, y: u16) -> Option<Cell> {
        self.streams
            .get(usize::from(x))
            .filter(|stream| stream.x == x)
            .and_then(|stream| stream.cell_at(y, self.spec))
    }
}

#[derive(Debug)]
struct Rain {
    width: u16,
    height: u16,
    layers: Vec<Layer>,
}

impl Rain {
    fn new(width: u16, height: u16, rng: &mut ThreadRng) -> Self {
        let layers = LAYERS
            .iter()
            .copied()
            .map(|spec| Layer::new(width, height, spec, rng))
            .collect();
        Self {
            width,
            height,
            layers,
        }
    }

    fn resize(&mut self, width: u16, height: u16, rng: &mut ThreadRng) {
        if self.width == width && self.height == height {
            return;
        }

        *self = Self::new(width, height, rng);
    }

    fn tick(&mut self, rng: &mut ThreadRng) {
        for layer in &mut self.layers {
            layer.tick(self.height, rng);
        }
    }

    fn cell_at(&self, x: u16, y: u16) -> Option<Cell> {
        self.layers.iter().find_map(|layer| layer.cell_at(x, y))
    }
}

struct TerminalGuard;

impl TerminalGuard {
    fn enter(stdout: &mut Stdout) -> io::Result<Self> {
        enable_raw_mode()?;
        execute!(
            stdout,
            EnterAlternateScreen,
            Hide,
            SetBackgroundColor(Color::Black),
            Clear(ClearType::All)
        )?;
        Ok(Self)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let mut stdout = io::stdout();
        let _ = execute!(stdout, ResetColor, Show, LeaveAlternateScreen);
    }
}

fn main() -> io::Result<()> {
    install_panic_restore_hook();

    let mut stdout = io::stdout();
    let _terminal = TerminalGuard::enter(&mut stdout)?;
    let mut rng = rand::thread_rng();
    let (width, height) = terminal::size()?;
    let mut rain = Rain::new(width, height, &mut rng);

    loop {
        let frame_started = Instant::now();
        if handle_events(&mut rain, &mut rng)? {
            break;
        }
        rain.tick(&mut rng);
        render(&mut stdout, &rain)?;

        let elapsed = frame_started.elapsed();
        if elapsed < FRAME_TIME {
            thread::sleep(FRAME_TIME - elapsed);
        }
    }

    Ok(())
}

fn install_panic_restore_hook() {
    let original_hook = panic::take_hook();
    panic::set_hook(Box::new(move |panic_info| {
        let _ = disable_raw_mode();
        let mut stdout = io::stdout();
        let _ = execute!(stdout, ResetColor, Show, LeaveAlternateScreen);
        original_hook(panic_info);
    }));
}

fn handle_events(rain: &mut Rain, rng: &mut ThreadRng) -> io::Result<bool> {
    while event::poll(Duration::ZERO)? {
        match event::read()? {
            Event::Key(key) if should_quit(key) => {
                return Ok(true);
            }
            Event::Resize(width, height) => {
                rain.resize(width, height, rng);
            }
            _ => {}
        }
    }

    Ok(false)
}

fn should_quit(key: KeyEvent) -> bool {
    matches!(key.code, KeyCode::Esc | KeyCode::Char('q'))
        || (matches!(key.code, KeyCode::Char('c')) && key.modifiers.contains(KeyModifiers::CONTROL))
}

fn render(stdout: &mut Stdout, rain: &Rain) -> io::Result<()> {
    queue!(stdout, MoveTo(0, 0), SetBackgroundColor(Color::Black))?;

    for y in 0..rain.height {
        queue!(stdout, MoveTo(0, y))?;
        for x in 0..rain.width {
            if let Some(cell) = rain.cell_at(x, y) {
                queue!(
                    stdout,
                    SetForegroundColor(color_for(cell.depth, cell.brightness)),
                    Print(cell.glyph)
                )?;
            } else {
                queue!(stdout, Print(' '))?;
            }
        }
    }

    stdout.flush()
}

fn color_for(depth: Depth, brightness: Brightness) -> Color {
    match (depth, brightness) {
        (Depth::Near, Brightness::Head) => Color::White,
        (Depth::Near, Brightness::Bright) => Color::Rgb {
            r: 175,
            g: 255,
            b: 155,
        },
        (Depth::Near, Brightness::Mid) => Color::Rgb {
            r: 65,
            g: 235,
            b: 70,
        },
        (Depth::Near, Brightness::Dim) => Color::Green,
        (Depth::Middle, Brightness::Head) => Color::Rgb {
            r: 180,
            g: 255,
            b: 180,
        },
        (Depth::Middle, Brightness::Bright) => Color::Rgb {
            r: 95,
            g: 210,
            b: 90,
        },
        (Depth::Middle, Brightness::Mid) => Color::Rgb {
            r: 35,
            g: 150,
            b: 45,
        },
        (Depth::Middle, Brightness::Dim) => Color::DarkGreen,
        (Depth::Far, Brightness::Head) => Color::Rgb {
            r: 70,
            g: 145,
            b: 75,
        },
        (Depth::Far, Brightness::Bright) => Color::Rgb {
            r: 35,
            g: 105,
            b: 40,
        },
        (Depth::Far, Brightness::Mid) => Color::Rgb {
            r: 18,
            g: 75,
            b: 25,
        },
        (Depth::Far, Brightness::Dim) => Color::Rgb { r: 8, g: 45, b: 12 },
    }
}

fn brightness_for_distance(distance: u16, length: u16) -> Brightness {
    match distance {
        0 => Brightness::Head,
        1..=2 => Brightness::Bright,
        d if d < length / 2 => Brightness::Mid,
        _ => Brightness::Dim,
    }
}

fn random_start(height: u16, rng: &mut ThreadRng) -> i32 {
    -rng.gen_range(0..i32::from(height.max(1)))
}

fn random_length(height: u16, spec: LayerSpec, rng: &mut ThreadRng) -> u16 {
    let min = spec.min_length.min(height.max(1));
    let max = ((height.max(1) * spec.max_length_percent) / 100).max(min);
    rng.gen_range(min..=max)
}

fn is_visible(x: u16, y: u16, head: i32, spec: LayerSpec, brightness: Brightness) -> bool {
    let opacity = opacity_for(spec, brightness);
    stable_noise(x, y, head, spec.depth) < opacity
}

fn opacity_for(spec: LayerSpec, brightness: Brightness) -> u8 {
    let brightness_bonus = match brightness {
        Brightness::Head => 20,
        Brightness::Bright => 12,
        Brightness::Mid => 0,
        Brightness::Dim => -18,
    };

    (i16::from(spec.opacity_percent) + brightness_bonus).clamp(8, 100) as u8
}

fn stable_noise(x: u16, y: u16, head: i32, depth: Depth) -> u8 {
    let depth_seed = match depth {
        Depth::Near => 0x9e37_79b9,
        Depth::Middle => 0x85eb_ca6b,
        Depth::Far => 0xc2b2_ae35,
    };
    let mut value = u32::from(x).wrapping_mul(0x27d4_eb2d)
        ^ u32::from(y).wrapping_mul(0x1656_67b1)
        ^ (head as u32).wrapping_mul(0x1b87_3593)
        ^ depth_seed;
    value ^= value >> 15;
    value = value.wrapping_mul(0x2c1b_3c6d);
    value ^= value >> 12;
    (value % 100) as u8
}

fn random_glyphs(height: u16, rng: &mut ThreadRng) -> Vec<char> {
    (0..height.max(1)).map(|_| random_glyph(rng)).collect()
}

fn random_glyph(rng: &mut ThreadRng) -> char {
    *GLYPHS
        .choose(rng)
        .expect("glyph source should never be empty")
}

#[cfg(test)]
mod tests {
    use super::*;
    use unicode_width::UnicodeWidthChar;

    #[test]
    fn rain_initializes_layered_streams_within_width() {
        let mut rng = rand::thread_rng();
        let rain = Rain::new(12, 24, &mut rng);

        assert_eq!(rain.layers.len(), LAYERS.len());
        assert!(rain.layers.iter().all(|layer| layer.streams.len() == 12));
        assert!(
            rain.layers
                .iter()
                .flat_map(|layer| &layer.streams)
                .all(|stream| stream.x < 12)
        );
    }

    #[test]
    fn tick_advances_stream_when_speed_threshold_is_met() {
        let mut rng = rand::thread_rng();
        let spec = LAYERS[0];
        let mut stream = Stream::new(0, 20, spec, &mut rng);
        stream.active = true;
        stream.head = 0;
        stream.speed = 1;
        stream.frame = 0;

        stream.tick(20, spec, &mut rng);

        assert_eq!(stream.head, 1);
    }

    #[test]
    fn stream_resets_after_trail_moves_past_bottom() {
        let mut rng = rand::thread_rng();
        let spec = LAYERS[1];
        let mut stream = Stream::new(0, 10, spec, &mut rng);
        stream.head = 20;
        stream.length = 5;
        stream.speed = 1;
        stream.frame = 0;

        stream.tick(10, spec, &mut rng);

        assert!(stream.head <= 0);
    }

    #[test]
    fn brightness_classification_is_stable() {
        assert_eq!(brightness_for_distance(0, 10), Brightness::Head);
        assert_eq!(brightness_for_distance(1, 10), Brightness::Bright);
        assert_eq!(brightness_for_distance(3, 10), Brightness::Mid);
        assert_eq!(brightness_for_distance(8, 10), Brightness::Dim);
    }

    #[test]
    fn glyph_source_only_contains_single_width_characters() {
        assert!(GLYPHS.iter().all(|glyph| glyph.width() == Some(1)));
    }

    #[test]
    fn opacity_varies_by_depth_and_brightness() {
        assert!(
            opacity_for(LAYERS[0], Brightness::Head) > opacity_for(LAYERS[2], Brightness::Head)
        );
        assert!(
            opacity_for(LAYERS[1], Brightness::Bright) > opacity_for(LAYERS[1], Brightness::Dim)
        );
    }
}
