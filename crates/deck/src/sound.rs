//! Hearing and recording. Nothing is open unless it is in use.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use decks_core::{
    Fault,
    audio::{Clip, Frame, RATE},
    live::{self, Levels, Live},
    pedals::Rig,
    song,
    tracks::Mix,
};
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::Ordering::{Acquire, Relaxed, Release};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// What a sound goes through while it plays.
#[derive(Clone)]
pub struct Through {
    pub rig: Rig,
    /// Seconds between echoes that are in step.
    pub gap: f32,
    /// Off: the bare sound, to compare.
    pub on: bool,
    /// Of a song with many players: the one with the pedals, and all the others.
    pub parts: Option<[Arc<Clip>; 2]>,
}

impl Through {
    fn same(&self, o: &Through) -> bool {
        self.rig == o.rig && self.gap == o.gap && self.on == o.on && same_parts(&self.parts, &o.parts)
    }
}

fn same_parts(a: &Option<[Arc<Clip>; 2]>, b: &Option<[Arc<Clip>; 2]>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(&a[0], &b[0]) && Arc::ptr_eq(&a[1], &b[1]),
        (a, b) => a.is_none() && b.is_none(),
    }
}

/// Between the thread that works out what the pedals do and the sound card's own, which must never wait.
struct Pipe {
    frames: Vec<AtomicU64>,
    /// Where in the sound each of them is.
    places: Vec<AtomicUsize>,
    /// How many were put in and taken out, ever.
    made: AtomicUsize,
    used: AtomicUsize,
    /// The sound card is asked to say where the pipe takes over, and says so here, plus one.
    ask: AtomicBool,
    start: AtomicUsize,
    /// Wait for the pipe in silence, because nothing was heard yet.
    hold: AtomicBool,
    /// The most frames the sound card wanted at once.
    most: AtomicUsize,
    end: AtomicBool,
    want: Mutex<Through>,
}

/// More than enough for any sound card.
const PIPE: usize = 32_768;
const PIECE: usize = 256;
/// From the bare sound to the one with pedals, and back.
const FADE: usize = RATE as usize / 80;

impl Pipe {
    fn new() -> Arc<Pipe> {
        Arc::new(Pipe {
            frames: (0..PIPE).map(|_| AtomicU64::new(0)).collect(),
            places: (0..PIPE).map(|_| AtomicUsize::new(0)).collect(),
            made: AtomicUsize::new(0),
            used: AtomicUsize::new(0),
            ask: AtomicBool::new(false),
            start: AtomicUsize::new(0),
            hold: AtomicBool::new(false),
            most: AtomicUsize::new(0),
            end: AtomicBool::new(false),
            want: Mutex::new(Through { rig: Rig::default(), gap: 0.4, on: false, parts: None }),
        })
    }

    fn take(&self) -> Option<(Frame, usize)> {
        let k = self.used.load(Relaxed);
        if k == self.made.load(Acquire) {
            return None;
        }
        let v = self.frames[k % PIPE].load(Relaxed);
        let at = self.places[k % PIPE].load(Relaxed);
        self.used.store(k + 1, Release);
        Some(([f32::from_bits((v >> 32) as u32), f32::from_bits(v as u32)], at))
    }

    fn ready(&self) -> usize {
        self.made.load(Acquire) - self.used.load(Relaxed)
    }

    /// Leave out up to so many. Says how many it were.
    fn skip(&self, n: usize) -> usize {
        let n = n.min(self.ready());
        self.used.fetch_add(n, Release);
        n
    }

    fn put(&self, all: &[Frame], at: &[usize]) {
        let k = self.made.load(Relaxed);
        for (i, (f, at)) in all.iter().zip(at).enumerate() {
            self.frames[(k + i) % PIPE].store(u64::from(f[0].to_bits()) << 32 | u64::from(f[1].to_bits()), Relaxed);
            self.places[(k + i) % PIPE].store(*at, Relaxed);
        }
        self.made.store(k + all.len(), Release);
    }
}

/// What can be played: a sound, or tracks that are added up as they are heard.
#[derive(Clone)]
pub enum Sound {
    Clip(Arc<Clip>),
    Mix(Arc<Mix>),
}

impl Sound {
    fn len(&self) -> usize {
        match self {
            Sound::Clip(c) => c.frames.len(),
            Sound::Mix(m) => m.end,
        }
    }

    fn frame(&self, i: usize) -> Frame {
        match self {
            Sound::Clip(c) => c.frames.get(i).copied().unwrap_or_default(),
            Sound::Mix(m) => m.frame(i),
        }
    }

    fn same(&self, o: &Sound) -> bool {
        match (self, o) {
            (Sound::Clip(a), Sound::Clip(b)) => Arc::ptr_eq(a, b),
            (Sound::Mix(a), Sound::Mix(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }

    fn stretch(&self, from: usize, to: usize) -> Vec<Frame> {
        match self {
            Sound::Clip(c) => c.frames[from.min(c.frames.len())..to.min(c.frames.len())].to_vec(),
            Sound::Mix(m) => m.stretch(from, to),
        }
    }

    /// Enough of it to measure how loud it is.
    fn some(&self, near: usize) -> Vec<Frame> {
        match self {
            Sound::Clip(c) => live::some(&c.frames, 5.0),
            Sound::Mix(m) => m.stretch(near, near + RATE as usize * 5),
        }
    }
}

type Tape = Arc<Mutex<(Sound, usize)>>;

/// What the sound card's own thread does. It never waits and never lets go of a sound.
struct Head {
    now: (Sound, usize),
    /// Tracks as they were before a change, and how many more frames of them are heard.
    was: Option<(Sound, usize)>,
    tape: Tape,
    round: Arc<AtomicBool>,
    pipe: Arc<Pipe>,
    pos: Arc<AtomicUsize>,
    /// How many more frames it plays by itself before those in the pipe begin.
    until: usize,
    /// It plays from the pipe.
    joined: bool,
    /// Frames it played by itself since then. The same ones in the pipe are too late.
    owed: usize,
    /// The pipe ran dry, the last that was heard, and how far that is from what comes next.
    dry: bool,
    end: Frame,
    jump: Frame,
    i: usize,
    first: usize,
    from: usize,
    /// The desk's rate, and the card's.
    slow: (u64, u64),
    ch: usize,
    /// What is counted before it begins, and how much of that is still to come.
    lead: Arc<Clip>,
    left: Arc<AtomicUsize>,
}

impl Head {
    fn fill(&mut self, out: &mut [f32]) {
        let left = self.left.load(Relaxed);
        if left == 0 {
            return self.song(out);
        }
        let n = left.min(out.len() / self.ch);
        let from = self.lead.frames.len() - left;
        let (count, rest) = out.split_at_mut(n * self.ch);
        for (o, f) in count.chunks_mut(self.ch).zip(&self.lead.frames[from..]) {
            o.fill(0.0);
            o[0] = f[0];
            if self.ch > 1 {
                o[1] = f[1];
            }
        }
        self.left.store(left - n, Relaxed);
        if !rest.is_empty() {
            self.song(rest);
        }
    }

    fn song(&mut self, out: &mut [f32]) {
        // If it is being changed this moment, the old one does once more.
        if let Ok(t) = self.tape.try_lock() {
            let twins = match (&self.now.0, &t.0) {
                // What begins comes at once: the first stroke of a song must not be faded in.
                (Sound::Clip(a), Sound::Clip(_)) => !a.is_empty(),
                (Sound::Mix(_), Sound::Mix(_)) => true,
                _ => false,
            };
            if twins && !self.now.0.same(&t.0) {
                self.was = Some((self.now.0.clone(), FADE));
            }
            self.now.clone_from(&t);
        }
        let (part, last) = &self.now;
        let before = &mut self.was;
        let (w, first, round) = (&self.pipe, self.first, self.round.load(Relaxed));
        let many = out.len() / self.ch;
        // The first time it often takes far more than ever after.
        w.most.store(many.max(w.most.load(Relaxed) * 7 / 8), Relaxed);
        let held = w.hold.load(Relaxed);
        if self.until == usize::MAX && w.ask.load(Acquire) {
            self.until = if held { 0 } else { many + RATE as usize / 50 };
            let long = last.saturating_sub(first).max(1);
            let at = self.i + self.until;
            let at = if round { at % long } else { at.min(long) };
            w.start.store(first + at + 1, Release);
        }
        let mut bare = |i: &mut usize| {
            if first + *i >= *last && round {
                *i = 0;
            }
            *i += 1;
            let k = first + *i - 1;
            let f = if k < *last { part.frame(k) } else { Frame::default() };
            // One moment of both, so that a track that is switched off doesn't click.
            match before {
                Some((b, n)) if *n > 0 => {
                    *n -= 1;
                    let (b, t) = (if k < *last { b.frame(k) } else { Frame::default() }, *n as f32 / FADE as f32);
                    std::array::from_fn(|c| f[c] * (1.0 - t) + b[c] * t)
                }
                _ => f,
            }
        };
        // From one to the other, once there is enough in the pipe that it won't run dry at once.
        let mut mix = None;
        if !self.joined {
            self.owed -= w.skip(self.owed);
        }
        if !self.joined && self.until == 0 && self.owed == 0 && w.ready() >= many.max(FADE) {
            (self.joined, mix) = (true, Some(0).filter(|_| !held));
        }
        for o in out.chunks_mut(self.ch) {
            o.fill(0.0);
            let f = if self.joined {
                // Nothing there, on a very busy computer: it fades for a moment, and nothing is lost.
                match w.take() {
                    None => {
                        self.dry = true;
                        self.end.map(|v| v * 0.99)
                    }
                    Some((f, at)) => {
                        let was = mix.filter(|n| *n < FADE).map(|n| (bare(&mut self.i), n as f32 / FADE as f32));
                        self.i = at.saturating_sub(first) + 1;
                        mix = mix.map(|n| n + 1);
                        let f = was.map_or(f, |(b, t)| std::array::from_fn(|k| b[k] * (1.0 - t) + f[k] * t));
                        if std::mem::take(&mut self.dry) {
                            self.jump = std::array::from_fn(|k| self.end[k] - f[k]);
                        }
                        let j = self.jump;
                        self.jump = j.map(|v| if v.abs() < 1e-5 { 0.0 } else { v * 0.99 });
                        [f[0] + j[0], f[1] + j[1]]
                    }
                }
            } else if held {
                continue;
            } else {
                if self.until == 0 {
                    self.owed += 1;
                } else if self.until != usize::MAX {
                    self.until -= 1;
                }
                bare(&mut self.i)
            };
            self.end = f;
            if self.ch == 1 {
                o[0] = (f[0] + f[1]) / 2.0;
            } else {
                o[..2].copy_from_slice(&f);
            }
        }
        self.pos.store(self.from + (self.i as u64 * self.slow.0 / self.slow.1) as usize, Relaxed);
    }
}

/// Send what plays through the pedals, always a little ahead of what is heard. `first`: where the
/// sound begins again if it goes round.
fn pump(pipe: &Arc<Pipe>, tape: &Tape, round: &AtomicBool, first: usize) {
    let now = || pipe.want.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let sound = || tape.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let (mut want, (mut clip, mut last)) = (now(), sound());
    let mut parts = want.parts.clone();
    // What goes through the pedals.
    let main = |parts: &Option<[Arc<Clip>; 2]>, all: &Sound| parts.as_ref().map_or(all.clone(), |p| Sound::Clip(p[0].clone()));
    let mut it = main(&parts, &clip);
    // A short look is enough to begin with. A better one is taken while it plays.
    let near = pipe.start.load(Acquire).saturating_sub(1).max(first);
    let from = near.min(it.len());
    let some = live::some(&it.stretch(from, from + RATE as usize * if matches!(it, Sound::Mix(_)) { 2 } else { 20 }), 1.5);
    let mut live = Live::new(&Levels::of(some, &want.rig, want.gap), &want.rig, want.gap);
    let mut set = want.clone();
    let (send, news) = std::sync::mpsc::channel::<Levels>();
    let (mut looking, mut look) = (false, true);

    pipe.ask.store(true, Release);
    let mut at = loop {
        match pipe.start.load(Acquire) {
            _ if pipe.end.load(Relaxed) => return,
            0 => std::thread::sleep(Duration::from_millis(1)),
            n => break n - 1,
        }
    };
    // How much of what comes out went through the pedals.
    let mut much = f32::from(want.on);
    let (mut wet, mut dry, mut places) = ([[0f32; 2]; PIECE], [[0f32; 2]; PIECE], [0usize; PIECE]);
    while !pipe.end.load(Relaxed) {
        // Twice what the card takes at once, and never less than it takes a busy computer to get back here.
        let ahead = (pipe.most.load(Relaxed) * 2).clamp(RATE as usize / 25, PIPE - PIECE);
        if pipe.made.load(Relaxed) - pipe.used.load(Acquire) >= ahead {
            std::thread::sleep(Duration::from_millis(3));
            continue;
        }
        want = now();
        let new = sound();
        if !new.0.same(&clip) || new.1 != last {
            (clip, last) = new;
            look = true;
        }
        // From one player to another by way of the song as it is, which is too short to notice.
        let same = same_parts(&parts, &want.parts);
        if !same && much == 0.0 {
            parts = want.parts.clone();
        }
        let other = main(&parts, &clip);
        look |= !other.same(&it);
        it = other;
        if (set.rig != want.rig || set.gap != want.gap) && want.on && live.settled() {
            live.set(&want.rig, want.gap);
            (set, look) = (want.clone(), true);
        }
        while let Ok(l) = news.try_recv() {
            live.level(&l);
            looking = false;
        }
        if look && !looking {
            (look, looking) = (false, true);
            let (send, it, rig, gap, near) = (send.clone(), it.clone(), set.rig.clone(), set.gap, at);
            std::thread::spawn(move || {
                let _ = send.send(Levels::of(it.some(near), &rig, gap));
            });
        }
        for i in 0..PIECE {
            if at >= last && round.load(Relaxed) {
                at = first.min(last);
            }
            places[i] = at;
            let here = at < last;
            let get = |c: &Sound| if here { c.frame(at) } else { Frame::default() };
            dry[i] = get(&clip);
            wet[i] = if it.same(&clip) { dry[i] } else { get(&it) };
            at += usize::from(here);
        }
        live.run(&mut wet);
        for i in 0..PIECE {
            let to = f32::from(want.on && same);
            much += (to - much).clamp(-1.0 / FADE as f32, 1.0 / FADE as f32);
            let other = parts.as_ref().and_then(|p| p[1].frames.get(places[i])).copied().unwrap_or_default();
            dry[i] = std::array::from_fn(|k| dry[i][k] * (1.0 - much) + song::rounded(wet[i][k] + other[k]) * much);
        }
        pipe.put(&dry, &places);
    }
}

/// How loud everything is that is heard here, 0 to 1. What is saved or recorded isn't changed by it.
static LOUD: AtomicU32 = AtomicU32::new(1f32.to_bits());

pub fn set_loud(to: f32) {
    LOUD.store(to.clamp(0.0, 1.0).to_bits(), Relaxed);
}

/// How loud the left and the right side are, 0 to 1. Not in what is saved either.
static SIDES: [AtomicU32; 2] = [AtomicU32::new(1f32.to_bits()), AtomicU32::new(1f32.to_bits())];

pub fn set_sides(to: [f32; 2]) {
    SIDES.iter().zip(to).for_each(|(s, v)| s.store(v.clamp(0.0, 1.0).to_bits(), Relaxed));
}

fn all_loud() -> [f32; 2] {
    let all = f32::from_bits(LOUD.load(Relaxed));
    std::array::from_fn(|i| all * f32::from_bits(SIDES[i].load(Relaxed)))
}

pub struct Player {
    pub deck: usize,
    pub end: usize,
    /// How long the whole sound is.
    all: usize,
    late: Arc<AtomicU32>,
    pos: Arc<AtomicUsize>,
    lost: Arc<AtomicBool>,
    /// What is playing, and where it ends. It can be changed as it plays.
    tape: Tape,
    /// Round and round, until it is stopped.
    round: Arc<AtomicBool>,
    /// The sound card runs at the desk's own rate.
    direct: bool,
    /// The version before this one. Letting go of a whole song takes long enough to be heard, so it
    /// must never be the sound card's thread that does it.
    old: Option<Sound>,
    /// Where it was when last looked at, and since when.
    seen: (usize, Instant),
    /// Where and when it began.
    born: (usize, Instant),
    pipe: Arc<Pipe>,
    piped: bool,
    first: usize,
    left: Arc<AtomicUsize>,
    rate: u32,
    /// Kept here, so that the sound card's thread is never the last to let go of it.
    _lead: Arc<Clip>,
    _stream: cpal::Stream,
}

impl Player {
    pub fn start(deck: usize, clip: &Arc<Clip>, from: usize, end: usize) -> Result<Player, Fault> {
        Player::begin(deck, &Sound::Clip(clip.clone()), from, 0, end, None)
    }

    /// The same after something that is counted first. Where it is stays at `from` until then.
    pub fn after(deck: usize, clip: &Arc<Clip>, from: usize, end: usize, lead: Option<Clip>) -> Result<Player, Fault> {
        Player::begin(deck, &Sound::Clip(clip.clone()), from, 0, end, lead)
    }

    /// The same for tracks. It begins `into` frames after `from`, and `around` goes back to `from`.
    pub fn mix(deck: usize, mix: &Arc<Mix>, from: usize, into: usize, end: usize, lead: Option<Clip>) -> Result<Player, Fault> {
        Player::begin(deck, &Sound::Mix(mix.clone()), from, into, end, lead)
    }

    fn begin(deck: usize, clip: &Sound, from: usize, into: usize, end: usize, lead: Option<Clip>) -> Result<Player, Fault> {
        let device = cpal::default_host().default_output_device().ok_or_else(|| Fault::deck("No speakers or headphones found"))?;
        let bad = |e: &dyn std::fmt::Display| Fault::deck(format!("Can't play: {e}"));
        let config = device.default_output_config().map_err(|e| bad(&e))?;
        // The rate offered first is often 44100, even where the desk's own works just as well.
        // At any other rate the whole sound has to be converted before the first of it is heard.
        let own = device.supported_output_configs().ok().and_then(|mut all| {
            all.find(|c| {
                c.channels() == config.channels()
                    && c.sample_format() == cpal::SampleFormat::F32
                    && (c.min_sample_rate().0..=c.max_sample_rate().0).contains(&RATE)
            })
        });
        let config = own.map_or(config, |c| c.with_sample_rate(cpal::SampleRate(RATE)));
        let (rate, ch) = (config.sample_rate().0, usize::from(config.channels()));
        // At the desk's own rate nothing is copied, so playing starts at once from anywhere.
        let (part, first, last) = if rate == RATE {
            (clip.clone(), from, end.min(clip.len()))
        } else {
            let frames = decks_core::audio::resample(&clip.stretch(from, end), f64::from(RATE) / f64::from(rate));
            let n = frames.len();
            (Sound::Clip(Arc::new(Clip { frames })), 0, n)
        };
        let (pos, lost) = (Arc::new(AtomicUsize::new(from + into)), Arc::new(AtomicBool::new(false)));
        let late = Arc::new(AtomicU32::new(0));
        let round = Arc::new(AtomicBool::new(false));
        let tape = Arc::new(Mutex::new((part, last)));
        let pipe = Pipe::new();
        let mut lead = lead.unwrap_or_default();
        if rate != RATE {
            lead.frames = decks_core::audio::resample(&lead.frames, f64::from(RATE) / f64::from(rate));
        }
        let (lead, left) = (Arc::new(lead), Arc::new(AtomicUsize::new(0)));
        left.store(lead.frames.len(), Relaxed);
        let stream = {
            let mut head = Head {
                now: (Sound::Clip(Arc::default()), 0),
                was: None,
                tape: tape.clone(),
                round: round.clone(),
                pipe: pipe.clone(),
                pos: pos.clone(),
                until: usize::MAX,
                joined: false,
                owed: 0,
                dry: false,
                end: [0.0; 2],
                jump: [0.0; 2],
                i: (into as u64 * u64::from(rate) / u64::from(RATE)) as usize,
                first,
                from,
                slow: (u64::from(RATE), u64::from(rate)),
                ch,
                lead: lead.clone(),
                left: left.clone(),
            };
            let (l, d) = (lost.clone(), late.clone());
            let mut loud = all_loud();
            // A tenth of a second is kept ready, and that is most of how late a pedal is heard. With half
            // of it the sound had holes in it now and then, on a computer that was busy.
            let wanted = cpal::StreamConfig { channels: ch as u16, sample_rate: cpal::SampleRate(rate), buffer_size: cpal::BufferSize::Default };
            device.build_output_stream(
                &wanted,
                move |out: &mut [f32], info: &cpal::OutputCallbackInfo| {
                    let t = info.timestamp();
                    let wait = t.playback.duration_since(&t.callback).unwrap_or_default().as_secs_f32();
                    d.store((wait + (out.len() / ch) as f32 / rate as f32).to_bits(), Relaxed);
                    head.fill(out);
                    let to = all_loud();
                    let step: [f32; 2] = std::array::from_fn(|i| (to[i] - loud[i]) / (out.len() / ch).max(1) as f32);
                    if to != [1.0; 2] || step != [0.0; 2] {
                        for f in out.chunks_mut(ch) {
                            loud = [loud[0] + step[0], loud[1] + step[1]];
                            f.iter_mut().enumerate().for_each(|(i, s)| *s *= loud[i % 2]);
                        }
                    }
                    loud = to;
                },
                move |_| l.store(true, Relaxed),
                None,
            )
        };
        let stream = stream.map_err(|e| bad(&e))?;
        stream.play().map_err(|e| bad(&e))?;
        Ok(Player {
            deck,
            end,
            all: clip.len(),
            pos,
            late,
            lost,
            tape,
            round,
            direct: rate == RATE,
            old: None,
            seen: (from + into, Instant::now()),
            born: (from + into, Instant::now()),
            pipe,
            piped: false,
            first,
            left,
            rate,
            _lead: lead,
            _stream: stream,
        })
    }

    /// Send it through pedals from now on, or through others, or through none. It is heard within a
    /// tenth of a second, in the middle of a note if need be.
    pub fn through(&mut self, t: Through) {
        // An empty board too, so that the first pedal is heard as soon as the second.
        if !self.piped && !t.on {
            return;
        }
        {
            let mut w = self.pipe.want.lock().unwrap_or_else(|e| e.into_inner());
            if self.piped && w.same(&t) {
                return;
            }
            // Letting go of the old parts is done here, not where the sound is made.
            let _old = std::mem::replace(&mut *w, t);
        }
        if !std::mem::replace(&mut self.piped, true) {
            self.pipe
                .hold
                .store(self.left.load(Relaxed) == 0 && self.at() == self.born.0 && self.born.1.elapsed() < Duration::from_millis(30), Relaxed);
            let (pipe, tape, round, first) = (self.pipe.clone(), self.tape.clone(), self.round.clone(), self.first);
            std::thread::spawn(move || pump(&pipe, &tape, &round, first));
        }
    }

    /// What it goes through now.
    pub fn board(&self) -> Option<Through> {
        self.pipe.want.lock().ok().filter(|_| self.piped).map(|w| w.clone())
    }

    /// The same, but over and over from where it began.
    /// Round and round, beginning at `at`.
    pub fn over(deck: usize, clip: &Arc<Clip>, at: usize) -> Result<Player, Fault> {
        Player::begin(deck, &Sound::Clip(clip.clone()), 0, at, clip.frames.len(), None).map(Player::around)
    }

    pub fn around(self) -> Player {
        self.round.store(true, Relaxed);
        self
    }

    /// Go on in the same place in another version of the sound. False if it has to be started again.
    pub fn swap(&mut self, clip: &Arc<Clip>) -> bool {
        self.change(Sound::Clip(clip.clone()), clip.frames.len())
    }

    /// The same for tracks, up to `end`.
    pub fn remix(&mut self, mix: &Arc<Mix>, end: usize) -> bool {
        self.change(Sound::Mix(mix.clone()), end.min(mix.end))
    }

    fn change(&mut self, to: Sound, end: usize) -> bool {
        let Ok(mut t) = self.tape.lock() else { return false };
        if self.direct {
            self.all = to.len();
            self.end = end;
            let was = std::mem::replace(&mut *t, (to, end));
            drop(t);
            self.old = Some(was.0);
        }
        self.direct
    }

    /// The sound card has asked for nothing for a while. After it was once kept waiting, some sound
    /// servers never go on by themselves.
    pub fn stuck(&mut self) -> bool {
        // Counting is going on too.
        let at = self.at() + self.left.load(Relaxed);
        if at != self.seen.0 {
            self.seen = (at, Instant::now());
        }
        // The first time through pedals takes a moment to get ready.
        let long = if self.piped && self.pipe.start.load(Relaxed) == 0 { 3000 } else { 400 };
        !self.done() && self.seen.1.elapsed() > Duration::from_millis(long)
    }

    /// Start again from where it stopped.
    pub fn again(&self) -> Result<Player, Fault> {
        let clip = if self.direct { self.tape.lock().map(|t| t.0.clone()).ok() } else { None };
        let round = self.round.load(Relaxed);
        // What goes round goes on from here, and still goes back to its own beginning.
        let (from, into) = if round { (self.first, self.at().saturating_sub(self.first)) } else { (self.at(), 0) };
        let p = Player::begin(self.deck, &clip.ok_or_else(|| Fault::deck("The sound card stopped. Press PLAY again"))?, from, into, self.end, None)?;
        let mut p = if round { p.around() } else { p };
        if let Some(t) = self.board() {
            p.through(t);
        }
        Ok(p)
    }

    /// How long the whole sound is, in frames.
    pub fn all(&self) -> usize {
        self.all.max(1)
    }

    /// The same sound from another place: 0 is its beginning and 1 its end.
    pub fn jump(&self, to: f32) -> Result<Player, Fault> {
        let to = ((f64::from(to.clamp(0.0, 1.0)) * self.all as f64) as usize).min(self.all.saturating_sub(1));
        let clip = if self.direct { self.tape.lock().map(|t| t.0.clone()).ok() } else { None };
        let clip = clip.ok_or_else(|| Fault::deck("Stop this one first, to begin somewhere else"))?;
        let round = self.round.load(Relaxed);
        let mut p = if round && to >= self.first && to < self.end {
            Player::begin(self.deck, &clip, self.first, to - self.first, self.end, None)?.around()
        } else {
            Player::begin(self.deck, &clip, to, 0, if to < self.end { self.end } else { self.all }, None)?
        };
        if let Some(t) = self.board() {
            p.through(t);
        }
        Ok(p)
    }

    /// How many seconds are still counted before it begins.
    pub fn counting(&self) -> f32 {
        self.left.load(Relaxed) as f32 / self.rate as f32
    }

    /// How long the sound card says it takes from `at` until that is heard, in seconds.
    pub fn late(&self) -> f32 {
        f32::from_bits(self.late.load(Relaxed))
    }

    pub fn at(&self) -> usize {
        self.pos.load(Relaxed).min(self.end)
    }
    pub fn done(&self) -> bool {
        self.at() >= self.end && !self.round.load(Relaxed) || self.lost.load(Relaxed)
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.pipe.end.store(true, Relaxed);
    }
}

/// A microphone or line in, as the sound server names it.
#[derive(Clone, Debug, PartialEq)]
pub struct Mic {
    pub id: String,
    pub name: String,
    pub channels: usize,
    /// The device's own names for its channels. Without them the server matches by guesswork,
    /// and whatever it can't match is silence.
    map: String,
}

/// Every real input. The sound server is asked first, because it can share a device that is in use.
pub fn mics() -> Vec<Mic> {
    let ask = |args: &[&str]| Command::new("pactl").args(args).env("LC_ALL", "C").output().ok().filter(|o| o.status.success());
    let mut found = Vec::new();
    if let Some(o) = ask(&["-f", "json", "list", "sources"]) {
        let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap_or_default();
        for s in v.as_array().into_iter().flatten() {
            let id = s["name"].as_str().unwrap_or_default();
            if id.is_empty() || s["properties"]["device.class"] == "monitor" || id.ends_with(".monitor") {
                continue;
            }
            // "s32le 20ch 48000Hz"
            let spec = s["sample_specification"].as_str().unwrap_or("");
            let channels = spec.split(' ').find_map(|p| p.strip_suffix("ch")?.parse().ok()).unwrap_or(2);
            let map = s["channel_map"].as_str().unwrap_or_default().to_string();
            found.push(Mic { id: id.into(), name: s["description"].as_str().unwrap_or(id).into(), channels, map });
        }
    }
    if found.is_empty()
        && let Some(d) = cpal::default_host().default_input_device()
        && let Ok(c) = d.default_input_config()
    {
        found.push(Mic {
            id: String::new(),
            name: d.name().unwrap_or_else(|_| "Default input".into()),
            channels: c.channels().into(),
            map: String::new(),
        });
    }
    found
}

pub struct Recorder {
    pub deck: usize,
    frames: Arc<Mutex<Vec<Frame>>>,
    level: Arc<AtomicU32>,
    ended: Arc<AtomicBool>,
    source: Source,
}

enum Source {
    Server(Child, Option<std::thread::JoinHandle<()>>),
    Direct(#[allow(dead_code)] cpal::Stream),
}

fn pick(all: &[f32], channel: usize) -> Frame {
    match channel {
        0 => [all[0], *all.get(1).unwrap_or(&all[0])],
        n => [*all.get(n - 1).unwrap_or(&0.0); 2],
    }
}

impl Recorder {
    pub fn start(deck: usize, mic: &Mic, channel: usize) -> Result<Recorder, Fault> {
        let (frames, level) = (Arc::new(Mutex::new(Vec::new())), Arc::new(AtomicU32::new(0)));
        let ended = Arc::new(AtomicBool::new(false));
        let ch = mic.channels.max(1);
        let (f, l) = (frames.clone(), level.clone());
        let keep = move |samples: &[f32]| {
            let new: Vec<Frame> = samples.chunks_exact(ch).map(|c| pick(c, channel)).collect();
            let top = new.iter().flatten().fold(0f32, |m, s| m.max(s.abs()));
            l.store(top.max(f32::from_bits(l.load(Relaxed)) * 0.85).to_bits(), Relaxed);
            f.lock().unwrap_or_else(|e| e.into_inner()).extend(new);
        };
        let source = if mic.id.is_empty() {
            let bad = |e: &dyn std::fmt::Display| Fault::deck(format!("Can't record: {e}"));
            let device = cpal::default_host().default_input_device().ok_or_else(|| Fault::deck("No microphone found"))?;
            let config = cpal::StreamConfig { channels: ch as u16, sample_rate: cpal::SampleRate(RATE), buffer_size: cpal::BufferSize::Default };
            let e = ended.clone();
            let stream = device.build_input_stream(&config, move |s: &[f32], _| keep(s), move |_| e.store(true, Relaxed), None);
            let stream = stream.map_err(|e| bad(&e))?;
            stream.play().map_err(|e| bad(&e))?;
            Source::Direct(stream)
        } else {
            let mut parec = Command::new("parec");
            if !mic.map.is_empty() {
                parec.arg(format!("--channel-map={}", mic.map));
            }
            let mut child = parec
                .args(["--raw", "--format=float32le", "--no-remix", "--latency-msec=30", "--client-name=Sue-No-Decks"])
                .arg(format!("--rate={RATE}"))
                .arg(format!("--channels={ch}"))
                .arg(format!("--device={}", mic.id))
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| Fault::deck(format!("Can't record: parec (pulseaudio-utils) didn't start: {e}")))?;
            let mut out = child.stdout.take().ok_or_else(|| Fault::deck("Can't record"))?;
            let e = ended.clone();
            let t = std::thread::spawn(move || {
                let whole = ch * 4;
                let (mut buf, mut have) = (vec![0u8; whole * 1024], 0);
                while let Ok(n) = out.read(&mut buf[have..]) {
                    if n == 0 {
                        break;
                    }
                    have += n;
                    let used = have / whole * whole;
                    let s: Vec<f32> = buf[..used].chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
                    keep(&s);
                    buf.copy_within(used..have, 0);
                    have -= used;
                }
                e.store(true, Relaxed);
            });
            Source::Server(child, Some(t))
        };
        Ok(Recorder { deck, frames, level, ended, source })
    }

    pub fn level(&self) -> f32 {
        f32::from_bits(self.level.load(Relaxed))
    }
    pub fn seconds(&self) -> f32 {
        self.frames.lock().map_or(0.0, |f| f.len() as f32 / RATE as f32)
    }
    pub fn ended(&self) -> bool {
        self.ended.load(Relaxed)
    }

    pub fn stop(mut self) -> Clip {
        if let Source::Server(child, thread) = &mut self.source {
            let _ = child.kill();
            let _ = child.wait();
            if let Some(t) = thread.take() {
                let _ = t.join();
            }
        }
        Clip { frames: std::mem::take(&mut *self.frames.lock().unwrap_or_else(|e| e.into_inner())) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_channel_is_picked_from_many() {
        assert_eq!(pick(&[0.1, 0.2, 0.3], 0), [0.1, 0.2]);
        assert_eq!(pick(&[0.1, 0.2, 0.3], 3), [0.3, 0.3]);
        assert_eq!(pick(&[0.1], 0), [0.1, 0.1]);
    }

    /// A sound card that isn't there takes a piece whenever a real one would. A pedal is stepped on, let
    /// go of, and stepped on again, while a sound goes round.
    #[test]
    fn a_pedal_is_heard_while_it_plays() {
        const TAKE: usize = 1024;
        let clip = Arc::new(Clip {
            frames: (0..RATE as usize).map(|i| [(i as f32 * std::f32::consts::TAU * 110.0 / RATE as f32).sin() * 0.2; 2]).collect(),
        });
        let end = clip.frames.len();
        for held in [false, true] {
            let (tape, pipe, round, pos) =
                (Arc::new(Mutex::new((Sound::Clip(clip.clone()), end))), Pipe::new(), Arc::new(AtomicBool::new(true)), Arc::new(AtomicUsize::new(0)));
            let mut head = Head {
                now: (Sound::Clip(Arc::default()), 0),
                was: None,
                tape: tape.clone(),
                round: round.clone(),
                pipe: pipe.clone(),
                pos: pos.clone(),
                until: usize::MAX,
                joined: false,
                owed: 0,
                dry: false,
                end: [0.0; 2],
                jump: [0.0; 2],
                i: 0,
                first: 0,
                from: 0,
                slow: (1, 1),
                ch: 2,
                lead: Arc::default(),
                left: Arc::default(),
            };
            let set = |board: &str, on: bool| {
                *pipe.want.lock().unwrap() = Through { rig: Rig { board: board.into(), ..Rig::default() }, gap: 0.4, on, parts: None }
            };
            let (mut all, mut places) = (Vec::new(), Vec::new());
            let start = Instant::now();
            let mut play = |blocks: usize| {
                for _ in 0..blocks {
                    let mut out = [0f32; TAKE * 2];
                    head.fill(&mut out);
                    all.extend(out.chunks(2).map(|f| f[0]));
                    places.push(pos.load(Relaxed));
                    let due = Duration::from_secs_f32(all.len() as f32 / RATE as f32);
                    std::thread::sleep(due.saturating_sub(start.elapsed()));
                }
            };
            if !held {
                play(12);
            }
            set("VERMIN 8 3", true);
            pipe.hold.store(held, Relaxed);
            let (p, t, r) = (pipe.clone(), tape.clone(), round.clone());
            let work = std::thread::spawn(move || pump(&p, &t, &r, 0));
            play(24);
            set("VERMIN 8 3", false);
            play(24);
            set("VERMIN 2 9 > SPROING 5", true);
            play(24);
            pipe.end.store(true, Relaxed);
            work.join().unwrap();
            // Through a pedal even the first frame isn't quite nothing.
            let silent = if held { all.iter().position(|v| *v != 0.0).unwrap_or(0) } else { 0 };
            let all = &all[silent..];
            // Where it is no longer the bare sound, by the wave that should be there.
            let bare = |i: usize| (all[i] - clip.frames[i % end][0]).abs() < 1e-3;
            let steps: Vec<bool> = (0..all.len() / 480).map(|k| (k * 480..k * 480 + 480).all(bare)).collect();
            let turns: Vec<usize> = (1..steps.len()).filter(|i| steps[*i] != steps[i - 1]).map(|i| i * 480 + silent).collect();
            let pressed: &[usize] = if held { &[24, 48] } else { &[12, 36, 60] };
            assert_eq!(turns.len(), pressed.len(), "held {held}: {turns:?}");
            for (t, p) in turns.iter().zip(pressed) {
                let late = (*t as f32 - (p * TAKE) as f32) / RATE as f32;
                assert!((-0.011..0.5).contains(&late), "heard after {late} s");
                println!("held {held}: heard after {late:.3} s");
            }
            assert_eq!(steps[0], !held, "a sound that starts with pedals has them from its first moment");
            assert!(all.windows(2).all(|w| (w[1] - w[0]).abs() < 0.12), "it clicks");
            assert!(places.windows(2).any(|w| w[1] < w[0]), "it goes round");
        }
    }

    /// Needs a sound server, so it only runs when asked: `cargo test -p sue-no-decks -- --ignored`.
    /// Records from a made-up input with four channels, and plays only silence.
    #[test]
    #[ignore]
    fn records_and_plays() {
        struct Gone(Vec<String>);
        impl Drop for Gone {
            fn drop(&mut self) {
                for m in self.0.iter().rev() {
                    let _ = Command::new("pactl").args(["unload-module", m]).status();
                }
            }
        }
        let mut made = Gone(Vec::new());
        let map = "channel_map=front-left,front-right,rear-left,rear-right";
        for args in [
            ["module-null-sink", "sink_name=decks_test", "channels=4", map].as_slice(),
            &["module-remap-source", "master=decks_test.monitor", "source_name=decks_test_in", "channels=4", map, "remix=no"],
        ] {
            let o = Command::new("pactl").arg("load-module").args(args).output().unwrap();
            assert!(o.status.success());
            made.0.push(String::from_utf8(o.stdout).unwrap().trim().into());
        }
        // A tone on the third channel only.
        let raw: Vec<u8> = (0..RATE * 4).flat_map(|i| [0.0, 0.0, (i as f32 * 0.03).sin() * 0.5, 0.0f32]).flat_map(f32::to_le_bytes).collect();
        let file = std::env::temp_dir().join(format!("tone-{}.raw", std::process::id()));
        std::fs::write(&file, raw).unwrap();
        let mut tone = Command::new("pacat")
            .args(["--raw", "--format=float32le", "--rate=48000", "--channels=4", "--device=decks_test", "--no-remix"])
            .arg(format!("--channel-map={}", &map[12..]))
            .arg(&file)
            .spawn()
            .unwrap();
        let mic = mics().into_iter().find(|m| m.id == "decks_test_in").expect("the input is listed");
        assert_eq!(mic.channels, 4);
        let take = |ch| {
            let r = Recorder::start(0, &mic, ch).unwrap();
            std::thread::sleep(Duration::from_millis(1200));
            assert!(!r.ended());
            r.stop()
        };
        let (third, first) = (take(3), take(1));
        let _ = tone.kill();
        let _ = tone.wait();
        std::fs::remove_file(file).unwrap();
        assert!(third.seconds() > 0.6, "{}", third.seconds());
        assert!(third.peaks(1)[0] > 0.3 && first.peaks(1)[0] < 0.01, "{:?} {:?}", third.peaks(1), first.peaks(1));

        let quiet = Clip { frames: vec![[0.0; 2]; RATE as usize / 2] };
        let p = Player::start(0, &Arc::new(quiet.clone()), 0, quiet.frames.len()).unwrap();
        std::thread::sleep(Duration::from_millis(250));
        assert!(p.at() > 0 && !p.done());
        std::thread::sleep(Duration::from_millis(900));
        assert!(p.done());

        // Round and round: it comes back to the beginning and doesn't end.
        let p = Player::start(0, &Arc::new(quiet.clone()), 0, quiet.frames.len()).unwrap().around();
        let mut seen = vec![];
        for _ in 0..30 {
            std::thread::sleep(Duration::from_millis(50));
            seen.push(p.at());
        }
        assert!(!p.done() && seen.windows(2).filter(|w| w[1] < w[0]).count() >= 2, "{seen:?}");
        drop(p);

        // A longer version put in while it plays goes on from the same place, to its own end.
        let mut p = Player::start(0, &Arc::new(quiet.clone()), 0, quiet.frames.len()).unwrap();
        std::thread::sleep(Duration::from_millis(250));
        // Whole songs, because letting go of one of those once kept the sound card waiting.
        let (was, start) = (p.at(), Instant::now());
        for i in 0..6 {
            assert!(p.swap(&Arc::new(Clip { frames: vec![[i as f32 * 1e-9; 2]; RATE as usize * 100] })), "it isn't playing at the desk's own rate");
            std::thread::sleep(Duration::from_millis(400));
            assert!(!p.stuck(), "it stopped after change {i}");
        }
        let (ran, went) = (start.elapsed().as_secs_f32(), (p.at() - was) as f32 / RATE as f32);
        assert!((went / ran - 1.0).abs() < 0.15, "{went} s of sound in {ran} s");
    }
}
