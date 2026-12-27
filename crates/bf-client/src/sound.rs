//! The sounds of the desk: what was heard for (`Watch`), which of them plays (`Mixer`) and
//! where it goes (`Output`). A sound answers something the player did or a notice that asks for
//! a look; nothing in the simulation or in the save knows of it, and whatever goes wrong here
//! costs the sound, never the game.

use std::path::Path;

pub use bf_ui_kit::sound::Cue;

use crate::settings::Settings;

/// The same sound is not heard again within this many seconds.
const REPEAT: f64 = 0.15;

/// The recordings of a sound, in `assets/sound/`; more than one take turns.
pub const fn takes(cue: Cue) -> &'static [&'static str] {
    match cue {
        Cue::Alert => &["alert.ogg"],
        Cue::FolderOpen => &["folder-open.ogg"],
        Cue::FolderClose => &["folder-close.ogg"],
        Cue::Tab => &["tab-1.ogg", "tab-2.ogg", "tab-3.ogg"],
        Cue::Sheet => &["sheet-1.ogg", "sheet-2.ogg", "sheet-3.ogg"],
    }
}

// ---------------------------------------------------------------------------------------------
// What was heard for

/// What lies on the desk in a frame, as far as sound goes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Desk {
    /// The open windows and the tab each shows.
    pub windows: Vec<(&'static str, u8)>,
    /// The country and the state whose sheet is out.
    pub sheet: (Option<usize>, Option<usize>),
}

/// What stands against the player, by a name that tells one from another. `None` in a part not
/// read yet: what it brings when it is first read is no news.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Notices {
    /// The country played: another one starts from what it finds.
    pub me: Option<String>,
    pub parts: [Option<Vec<String>>; 3],
}

impl Notices {
    /// The demands on the player's country and the wars declared on it, what its people are told
    /// of the others' intentions, and the crowd at the exchange.
    pub fn read(snap: &crate::sim::Snapshot) -> Self {
        let conflicts = snap.crises.as_deref().map(|v| {
            let demands = v.crises.iter().filter(|c| c.target == v.me);
            // The side that declared is the first.
            let wars = v.wars.iter().filter(|w| w.side_b.contains(&v.me));
            demands
                .map(|c| format!("demand {}", c.id))
                .chain(wars.map(|w| format!("war {}", w.id)))
                .collect()
        });
        let told = snap.history.as_deref().map(|h| {
            h.alerts
                .iter()
                .map(|a| format!("{} {:?} {:?}", a.by, a.what, a.since))
                .collect()
        });
        let mood = snap.government.as_deref().and_then(|g| g.mood.as_ref());
        Self {
            me: snap.player.clone(),
            parts: [
                conflicts,
                told,
                mood.map(|m| m.crowd.iter().cloned().collect()),
            ],
        }
    }
}

/// Compares each frame with the one before. One for each campaign on screen: what is already
/// there when it opens makes no sound.
#[derive(Clone, Debug, Default)]
pub struct Watch {
    desk: Option<Desk>,
    notices: Notices,
}

impl Watch {
    pub fn look(&mut self, desk: Desk, notices: Notices) -> Vec<Cue> {
        let mut out = Vec::new();
        if let Some(was) = &self.desk {
            let (before, now) = (&was.windows, &desk.windows);
            match (before.is_empty(), now.is_empty()) {
                (true, false) => out.push(Cue::FolderOpen),
                (false, true) => out.push(Cue::FolderClose),
                _ if before != now => out.push(Cue::Tab),
                _ => {}
            }
            if desk.sheet != was.sheet && desk.sheet != (None, None) {
                out.push(Cue::Sheet);
            }
        }
        self.desk = Some(desk);
        if notices.me == self.notices.me {
            let news = notices.parts.iter().zip(&self.notices.parts).any(|pair| {
                matches!(pair, (Some(now), Some(was)) if now.iter().any(|n| !was.contains(n)))
            });
            if news {
                out.push(Cue::Alert);
            }
        }
        self.notices = notices;
        out
    }
}

// ---------------------------------------------------------------------------------------------
// Which of them plays

/// Where the sounds go.
pub trait Output {
    /// Plays recording `take` of a sound, at an amplitude from 0 to 1. Never waits.
    fn play(&mut self, cue: Cue, take: usize, amplitude: f32);
}

/// Nowhere: a build without a device.
pub struct Silent;

impl Output for Silent {
    fn play(&mut self, _: Cue, _: usize, _: f32) {}
}

/// Chooses among the sounds asked for in a frame.
pub struct Mixer {
    out: Box<dyn Output>,
    /// When each sound last played and how many times it did, in the order of [`Cue::ALL`].
    heard: [(f64, usize); Cue::ALL.len()],
}

impl Mixer {
    pub fn new(out: Box<dyn Output>) -> Self {
        Self {
            out,
            heard: [(f64::NEG_INFINITY, 0); Cue::ALL.len()],
        }
    }

    /// Plays at most one of `asked`, the first in the order of [`Cue`], unless it was just heard.
    pub fn frame(&mut self, asked: &[Cue], now: f64, amplitude: f32) {
        let Some(&cue) = asked.iter().min() else {
            return;
        };
        let (last, times) = &mut self.heard[cue as usize];
        if amplitude <= 0.0 || now - *last < REPEAT {
            return;
        }
        let take = *times % takes(cue).len();
        *last = now;
        *times += 1;
        self.out.play(cue, take, amplitude);
    }
}

/// The amplitude of the effects: the general volume times theirs. Each is squared, so that the
/// middle of the scale sounds like half.
pub fn effects_amplitude(s: &Settings) -> f32 {
    if s.muted {
        return 0.0;
    }
    let part = |v: u32| (v.min(100) as f32 / 100.0).powi(2);
    part(s.volume_master) * part(s.volume_effects)
}

/// The computer's device, or nowhere in a build without one.
pub fn output(assets: &Path) -> Box<dyn Output> {
    #[cfg(feature = "audio-out")]
    return Box::new(speaker::Speaker::start(
        assets.join("sound"),
        speaker::device,
    ));
    #[cfg(not(feature = "audio-out"))]
    {
        let _ = assets;
        Box::new(Silent)
    }
}

/// True when this build can play a sound.
pub const HEARD: bool = cfg!(feature = "audio-out");

#[cfg(feature = "audio")]
pub mod speaker {
    //! Plays the recordings on a thread of its own: the frame leaves a request and goes on.

    use std::collections::HashMap;
    use std::path::{Path, PathBuf};
    use std::sync::mpsc::{Sender, channel};

    use rodio::source::Source;
    use rodio::{Decoder, buffer::SamplesBuffer};

    use super::{Cue, Output, takes};

    /// An open device: where the sounds are mixed, and what keeps it open.
    pub struct Device {
        pub mixer: rodio::mixer::Mixer,
        pub open: Box<dyn std::any::Any>,
    }

    /// The system's default device.
    #[cfg(feature = "audio-out")]
    pub fn device() -> Result<Device, String> {
        let mut sink = rodio::DeviceSinkBuilder::open_default_sink().map_err(|e| e.to_string())?;
        sink.log_on_drop(false);
        Ok(Device {
            mixer: sink.mixer().clone(),
            open: Box::new(sink),
        })
    }

    /// Reads a whole recording.
    pub fn read(file: &Path) -> Result<SamplesBuffer, String> {
        let bytes = std::fs::read(file).map_err(|e| e.to_string())?;
        let sound = Decoder::new_vorbis(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
        let (channels, rate) = (sound.channels(), sound.sample_rate());
        let samples: Vec<rodio::Sample> = sound.collect();
        if samples.is_empty() {
            return Err("no sound in it".into());
        }
        Ok(SamplesBuffer::new(channels, rate, samples))
    }

    pub struct Speaker {
        /// `None` once the thread is gone.
        requests: Option<Sender<(Cue, usize, f32)>>,
    }

    impl Speaker {
        /// The device is opened, and the recordings read, at the first sound: who plays muted
        /// opens nothing. A device that does not open, or a recording that cannot be read, is
        /// said once in the log.
        pub fn start(
            dir: PathBuf,
            device: impl FnOnce() -> Result<Device, String> + Send + 'static,
        ) -> Self {
            let (requests, inbox) = channel::<(Cue, usize, f32)>();
            let run = move || {
                let Ok(first) = inbox.recv() else { return };
                let device = match device() {
                    Ok(d) => d,
                    Err(e) => return log(&format!("no device: {e}")),
                };
                let mut sounds = HashMap::new();
                for cue in Cue::ALL {
                    for (i, name) in takes(cue).iter().enumerate() {
                        match read(&dir.join(name)) {
                            Ok(s) => _ = sounds.insert((cue, i), s),
                            Err(e) => log(&format!("{name}: {e}")),
                        }
                    }
                }
                for (cue, take, amplitude) in std::iter::once(first).chain(inbox) {
                    if let Some(s) = sounds.get(&(cue, take)) {
                        device.mixer.add(s.clone().amplify(amplitude));
                    }
                }
                drop(device.open);
            };
            let thread = std::thread::Builder::new().name("sound".into()).spawn(run);
            Self {
                requests: thread
                    .map_err(|e| log(&format!("no thread: {e}")))
                    .ok()
                    .map(|_| requests),
            }
        }
    }

    impl Output for Speaker {
        fn play(&mut self, cue: Cue, take: usize, amplitude: f32) {
            if let Some(r) = &self.requests
                && r.send((cue, take, amplitude)).is_err()
            {
                self.requests = None;
            }
        }
    }

    fn log(msg: &str) {
        eprintln!("between-frontiers: sound: {msg}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    type Played = Arc<Mutex<Vec<(Cue, usize)>>>;

    struct Recorder(Played);

    impl Output for Recorder {
        fn play(&mut self, cue: Cue, take: usize, _: f32) {
            self.0.lock().unwrap().push((cue, take));
        }
    }

    fn mixer() -> (Mixer, Played) {
        let played = Played::default();
        (Mixer::new(Box::new(Recorder(played.clone()))), played)
    }

    fn desk(windows: &[(&'static str, u8)], sheet: Option<usize>) -> Desk {
        Desk {
            windows: windows.to_vec(),
            sheet: (sheet, None),
        }
    }

    fn against(me: &str, part: Option<&[&str]>) -> Notices {
        Notices {
            me: Some(me.into()),
            parts: [
                part.map(|p| p.iter().map(|s| (*s).to_owned()).collect()),
                None,
                None,
            ],
        }
    }

    #[test]
    fn a_folder_opens_turns_and_closes() {
        let mut w = Watch::default();
        let none = Notices::default;
        // What a campaign opens with is silent.
        assert_eq!(w.look(desk(&[("war", 0)], Some(3)), none()), []);
        assert_eq!(w.look(desk(&[("war", 0)], Some(3)), none()), []);
        assert_eq!(w.look(desk(&[("war", 1)], Some(3)), none()), [Cue::Tab]);
        assert_eq!(w.look(desk(&[("economy", 1)], Some(3)), none()), [Cue::Tab]);
        assert_eq!(w.look(desk(&[], Some(3)), none()), [Cue::FolderClose]);
        assert_eq!(
            w.look(desk(&[("war", 0)], Some(3)), none()),
            [Cue::FolderOpen]
        );
        assert_eq!(w.look(desk(&[], None), none()), [Cue::FolderClose]);
        assert_eq!(w.look(desk(&[], Some(4)), none()), [Cue::Sheet]);
        // Put away: nothing.
        assert_eq!(w.look(desk(&[], None), none()), []);
    }

    #[test]
    fn only_what_comes_after_the_first_reading_alerts() {
        let mut w = Watch::default();
        let mut see = |n: Notices| w.look(Desk::default(), n);
        assert_eq!(see(against("SWE", None)), []);
        assert_eq!(see(against("SWE", Some(&["war 1"]))), []);
        assert_eq!(see(against("SWE", Some(&["war 1", "war 2"]))), [Cue::Alert]);
        assert_eq!(see(against("SWE", Some(&["war 1", "war 2"]))), []);
        // One that ends is no alert, nor is what another country finds.
        assert_eq!(see(against("SWE", Some(&["war 2"]))), []);
        assert_eq!(see(against("NOR", Some(&["war 3"]))), []);
        assert_eq!(see(against("NOR", Some(&["war 3", "war 4"]))), [Cue::Alert]);
    }

    #[test]
    fn one_sound_a_frame_the_weightiest_and_not_at_once_again() {
        let (mut m, played) = mixer();
        m.frame(&[Cue::Sheet, Cue::Tab, Cue::Alert], 1.0, 0.5);
        m.frame(&[], 1.01, 0.5);
        for t in [2.0, 2.1, 2.2, 2.4, 2.6] {
            m.frame(&[Cue::Tab], t, 0.5);
        }
        // Silent: neither played nor counted.
        m.frame(&[Cue::FolderOpen], 3.0, 0.0);
        m.frame(&[Cue::FolderOpen], 3.01, 0.5);
        assert_eq!(
            *played.lock().unwrap(),
            [
                (Cue::Alert, 0),
                (Cue::Tab, 0),
                (Cue::Tab, 1),
                (Cue::Tab, 2),
                (Cue::Tab, 0),
                (Cue::FolderOpen, 0),
            ]
        );
    }

    #[test]
    fn the_volume_follows_the_settings() {
        let mut s = Settings {
            volume_master: 100,
            volume_effects: 100,
            ..Settings::default()
        };
        assert_eq!(effects_amplitude(&s), 1.0);
        s.volume_master = 50;
        assert_eq!(effects_amplitude(&s), 0.25);
        s.volume_effects = 0;
        assert_eq!(effects_amplitude(&s), 0.0);
        s.volume_effects = 100;
        s.muted = true;
        assert_eq!(effects_amplitude(&s), 0.0);
    }

    #[cfg(feature = "audio")]
    mod with_audio {
        use super::super::speaker::{Device, Speaker, read};
        use super::*;
        use std::path::PathBuf;
        use std::sync::mpsc::channel;
        use std::time::Duration;

        fn dir() -> PathBuf {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/sound")
        }

        #[test]
        fn every_recording_is_there_and_is_read() {
            let mut bytes = 0;
            for cue in Cue::ALL {
                for name in takes(cue) {
                    let file = dir().join(name);
                    bytes += std::fs::metadata(&file).unwrap().len();
                    let peak = read(&file)
                        .unwrap_or_else(|e| panic!("{name}: {e}"))
                        .fold(0.0f32, |a, s| a.max(s.abs()));
                    assert!(peak > 0.01, "{name} is silent");
                }
            }
            assert!(bytes < 1_000_000, "{bytes} bytes of effects");
        }

        #[test]
        fn a_missing_or_broken_recording_is_an_error() {
            assert!(read(&dir().join("nothing.ogg")).is_err());
            assert!(read(&dir().join("SOURCES.md")).is_err());
        }

        /// A device whose mix the test reads.
        fn play(dir: PathBuf, cues: &[Cue]) -> f32 {
            let (tell, told) = channel();
            let mut s = Speaker::start(dir, move || {
                let two = std::num::NonZero::new(2).unwrap();
                let rate = std::num::NonZero::new(44_100).unwrap();
                let (mixer, mix) = rodio::mixer::mixer(two, rate);
                tell.send(mix).unwrap();
                Ok(Device {
                    mixer,
                    open: Box::new(()),
                })
            });
            for &c in cues {
                s.play(c, 0, 1.0);
            }
            let mix = told.recv_timeout(Duration::from_secs(20)).unwrap();
            // The thread ends once it has added them all.
            drop(s);
            let mut mix = mix;
            let mut peak = 0.0f32;
            for _ in 0..200 {
                peak = mix.by_ref().fold(peak, |a, s| a.max(s.abs()));
                if peak > 0.0 {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            peak
        }

        #[test]
        fn the_speaker_mixes_what_it_is_asked() {
            assert!(play(dir(), &[Cue::FolderOpen, Cue::Tab]) > 0.01);
            // No recordings: silence, and no panic.
            assert_eq!(play(dir().join("nowhere"), &[Cue::Tab]), 0.0);
        }

        #[test]
        fn a_device_that_does_not_open_only_costs_the_sound() {
            let mut s = Speaker::start(dir(), || Err("none".into()));
            for _ in 0..20 {
                s.play(Cue::Tab, 0, 1.0);
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    }
}
