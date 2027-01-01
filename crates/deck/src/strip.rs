//! The player at the bottom belongs to the page: PLAY plays what is being made there, and says what that is.
//! The songs in the player are one key away, on every page.

use crate::apart::{TAPE, WHOLE};
use crate::app::{Act, App, Op};
use crate::bench::{Make, SONG};
use crate::booth::{BOOTH, Bo};
use crate::casting::{Cast, HEARD};
use crate::charts::{CHART, Std};
use crate::jam::{BAND, Ja};
use crate::like::{LIKE, Li};
use crate::pages::Page;
use crate::plug::{PLUG, Plug};
use crate::rolo::{ROLO, Ro};
use crate::stomp::Stomp;
use crate::tracks::Tk;
use decks_core::audio::RATE;

/// What a page has to play.
pub struct Own {
    pub act: Act,
    pub title: String,
    /// Nothing is there yet.
    pub empty: bool,
    pub runs: bool,
    /// It was pressed, and is being made.
    pub waits: bool,
    /// Where it is and how long it is, in seconds. No length: nobody knows before it plays.
    pub at: f32,
    pub long: f32,
}

impl App {
    /// What PLAY plays on this page. None: the page has no music of its own, so it is the song in the player.
    pub fn own(&self) -> Option<Own> {
        let plays = |decks: &[usize]| self.player.as_ref().filter(|p| decks.contains(&p.deck));
        let own = |act, title: &str, empty, decks: &[usize], waits, (at, long): (f32, f32)| {
            let now = plays(decks);
            let (at, long) = match now {
                Some(p) if long <= 0.0 => (p.at() as f32 / RATE as f32, p.all() as f32 / RATE as f32),
                _ => (at, long),
            };
            Some(Own { act, title: title.into(), empty, runs: now.is_some(), waits: waits && now.is_none(), at, long })
        };
        let table = || (self.song_line().0, self.tracks.long());
        match self.page {
            Page::Build | Page::Make | Page::Guide if self.page == Page::Build || self.looped() && self.at_the_maker() => {
                let (b, clock) = (&self.bench, self.bench.song.clock());
                let place = (clock.at(self.beat()) as f32, clock.at(b.song.end() as f32) as f32);
                own(
                    Act::Make(Make::Play),
                    if self.page == Page::Build { "The song you are building" } else { "Your new song" },
                    b.song.blocks.is_empty(),
                    &[SONG],
                    b.waits(),
                    place,
                )
            }
            Page::Apart => {
                let a = Act::Apart(self.apart_space());
                own(a, "The song you took apart", self.apart.open.is_none(), &[WHOLE, TAPE], self.table_waits(), table())
            }
            Page::Tracks | Page::Mixer => {
                let name = if self.page == Page::Mixer { "Your mix" } else { "All your tracks" };
                own(Act::Tracks(Tk::Play), name, self.tracks.table.tracks.is_empty(), &[WHOLE], self.table_waits(), table())
            }
            Page::Songbook => {
                let c = &self.charts;
                let name = c.now.as_ref().map_or(String::new(), |w| format!("The band: {}", w.sheet().title));
                own(Act::Chart(Std::Play), &name, c.now.is_none(), &[CHART], c.waits(), (0.0, 0.0))
            }
            Page::Booth => {
                let (b, n) = (&self.booth, &self.booth.now);
                let empty = n.beat.is_none() && n.takes.is_empty() && n.behind.is_empty();
                let at = plays(&[BOOTH]).map_or(b.at, |p| p.at() as f32 / RATE as f32);
                own(Act::Booth(Bo::Play), "Your rap", empty, &[BOOTH], b.waits(), (at, b.long()))
            }
            Page::Plugins => {
                let s = &self.plugs;
                let name = s.plugin().map_or(String::new(), |p| format!("Through {}", p.name));
                own(Act::Plug(Plug::Play), &name, s.plugin().is_none(), &[PLUG], s.wanted, (0.0, 0.0))
            }
            Page::Pedals => {
                let o = own(Act::Stomp(Stomp::Play), "Through your pedals", false, &[SONG], self.stomps.making, (0.0, 0.0));
                o.map(|o| Own { runs: o.runs || self.plays_rig(), ..o })
            }
            Page::Players => {
                let who = self.casting.who();
                let name = who.map_or(String::new(), |m| format!("The player: {}", m.name));
                let empty = who.is_none_or(|m| m.versions.is_empty() && m.real.is_empty());
                own(Act::Cast(Cast::Play), &name, empty, &[HEARD], false, (0.0, 0.0))
            }
            // There it is whichever was touched last.
            Page::Whole if self.active > 1 => None,
            Page::Cut | Page::Notes | Page::Voice | Page::Whole => {
                let d = if matches!(self.page, Page::Cut | Page::Whole) { self.active.min(1) } else { 0 };
                let k = &self.decks[d];
                let name = format!("DECK {}: {}", ["A", "B"][d], k.name);
                let place = (self.line(d) as f32 / RATE as f32, k.clip.seconds());
                own(Act::Deck(d, Op::Play), &name, k.clip.is_empty(), &[d], false, place)
            }
            Page::Band | Page::Make | Page::Guide => {
                if self.page != Page::Band && !(self.written() && self.at_the_maker()) {
                    return None;
                }
                let b = &self.band;
                let at = (self.plays_band().unwrap_or(b.at), b.made.as_ref().map_or(0.0, crate::jam::Made::long));
                own(Act::Jam(Ja::Play), &self.band_name(), b.jam.band.is_empty(), &[BAND], b.waits() && !b.keeps(), at)
            }
            Page::Like => {
                let l = &self.like;
                let empty = l.all.is_empty() || self.like_source().is_none();
                let at = self.player.as_ref().filter(|p| p.deck == LIKE).map_or(l.at, |p| p.at() as f32 / RATE as f32);
                own(Act::Like(Li::Play), &self.like_name(), empty, &[LIKE], l.waits() && !l.keeps(), (at, l.long()))
            }
            Page::Sounds => {
                let c = self.rolo.card();
                let name = c.map_or(String::new(), |c| format!("The sound: {}", c.name));
                let o = own(Act::Rolo(Ro::Play), &name, c.is_none(), &[], false, (0.0, 0.0));
                o.map(|o| Own { runs: self.bench.finger.as_ref().is_some_and(|p| p.deck == ROLO), ..o })
            }
            _ => None,
        }
    }

    /// The same, while the person hasn't asked for their songs.
    pub fn shown(&self) -> Option<Own> {
        self.own().filter(|o| !o.empty && (!self.strip_song || self.page == Page::Whole))
    }

    /// PLAY at the bottom, and the space bar: always the one whose name is there.
    pub fn play(&mut self) {
        self.act(self.shown().map_or(Act::SongPlay, |o| o.act));
    }

    /// Stops it, and the next time it begins at the beginning.
    pub fn halt(&mut self) {
        if self.shown().is_none() {
            let other = self.other_sound().is_some();
            return self.act(if other { Act::Hush } else { Act::SongStop });
        }
        self.act(Act::Hush);
        self.place(0.0);
    }

    /// From here on the keys at the bottom are for the songs, or for the page. What is heard changes over.
    pub fn play_for(&mut self, songs: bool) {
        if self.strip_song == songs {
            return;
        }
        let was = self.player.is_some();
        self.act(Act::Hush);
        self.strip_song = songs;
        if was {
            self.play();
        }
    }

    /// Move the line of the page while nothing plays, as a part of all of it.
    pub fn place(&mut self, part: f32) {
        let Some(o) = self.shown() else { return };
        let to = o.long * part;
        match self.page {
            Page::Build | Page::Make | Page::Guide if self.page == Page::Build || self.looped() => {
                let beat = self.bench.song.clock().count(f64::from(to));
                self.go_to(beat);
            }
            Page::Apart | Page::Tracks | Page::Mixer => self.apart.song_at = to,
            Page::Booth => self.booth.at = to,
            Page::Like => self.like.at = to,
            Page::Band | Page::Make | Page::Guide => self.band.at = to,
            Page::Cut | Page::Notes | Page::Voice | Page::Whole => {
                if let Act::Deck(d, _) = o.act {
                    self.decks[d].at = (to * RATE as f32) as usize;
                }
            }
            _ => {}
        }
    }
}
