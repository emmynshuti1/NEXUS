//! What counts as speech. Two small neural networks, which are a part of the program, look at every 16 milliseconds and
//! say how likely it is that somebody speaks. Only where both agree there is a voice. Loudness alone cannot tell a voice
//! from a fan, a keyboard or the tones of NEXUS itself, and a recognition service that receives such noise invents words.
//!
//! Measured with 480 recordings of 40 everyday noises and 256 of speech in five languages, some of them quiet or with
//! noise behind them: loudness, as used until 1.4.0, took every noise for speech, and this takes 5 in 100, nearly all of
//! them voices without words such as laughing. No sentence was missed.
use earshot::Detector;
use nnnoiseless::DenoiseState;
use std::collections::VecDeque;

/// Samples in one step: 16 ms of 16 000 samples a second.
const STEP: usize = 256;
pub const RATE: usize = 16_000;
const fn steps(ms: usize) -> usize {
    ms * RATE / 1000 / STEP
}
/// From here on a step may belong to a word. Between words there is less.
const VOICE: f32 = 0.45;
/// A phrase begins when a good part of the last quarter of a second was voice.
const WINDOW: usize = steps(240);
const BEGIN: usize = steps(80);
/// Somewhere in a phrase both networks must be sure for as long as a syllable lasts.
const SURE: f32 = 0.85;
const SYLLABLE: usize = steps(160);
/// Kept from before the first sound, so that no beginning of a word is lost, and after the last one.
const LEAD: usize = steps(400);
const TAIL: usize = steps(260);

/// How likely each step is speech.
struct Judge {
    a: Box<Detector>,
    b: Box<DenoiseState<'static>>,
    /// The second network wants 48 000 samples a second in pieces of its own length.
    wide: Vec<f32>,
    before: f32,
    said: f32,
}
impl Judge {
    fn new() -> Self {
        Self { a: Detector::default_boxed(), b: DenoiseState::new(), wide: vec![], before: 0.0, said: 0.0 }
    }
    fn step(&mut self, s: &[i16]) -> f32 {
        for x in s {
            let (from, to) = (self.before, *x as f32);
            self.wide.extend([from + (to - from) / 3.0, from + (to - from) * 2.0 / 3.0, to]);
            self.before = to;
        }
        let mut out = [0.0; DenoiseState::FRAME_SIZE];
        while self.wide.len() >= DenoiseState::FRAME_SIZE {
            self.said = self.b.process_frame(&mut out, &self.wide[..DenoiseState::FRAME_SIZE]);
            self.wide.drain(..DenoiseState::FRAME_SIZE);
        }
        self.a.predict(s).as_f32() * self.said
    }
}

/// Cuts a stream of sound into phrases.
pub struct Ear {
    judge: Judge,
    rest: Vec<i16>,
    /// The sound of the phrase, or of the moment before it.
    kept: Vec<i16>,
    last: VecDeque<f32>,
    speaking: bool,
    sure: bool,
    quiet: usize,
    idle: usize,
    level: f32,
    pause: usize,
    longest: usize,
}
impl Ear {
    /// A phrase ends after `pause` milliseconds without speech, or after `longest` seconds.
    pub fn new(pause: usize, longest: usize) -> Self {
        Self { judge: Judge::new(), rest: vec![], kept: vec![], last: VecDeque::new(), speaking: false, sure: false, quiet: 0, idle: 0, level: 0.0, pause: steps(pause), longest: longest * RATE }
    }
    /// Whether somebody is in the middle of a phrase.
    pub fn speaking(&self) -> bool {
        self.speaking && self.sure
    }
    /// How loud it is, for the picture that moves with the voice.
    pub fn level(&self) -> f32 {
        self.level
    }
    /// Milliseconds since somebody spoke.
    pub fn idle(&self) -> usize {
        self.idle * STEP * 1000 / RATE
    }
    /// Takes more sound and returns the phrases that have ended in it.
    pub fn feed(&mut self, pcm: &[i16]) -> Vec<Vec<i16>> {
        self.rest.extend_from_slice(pcm);
        let all = std::mem::take(&mut self.rest);
        let (steps, rest) = all.as_chunks::<STEP>();
        self.rest = rest.to_vec();
        steps.iter().filter_map(|s| self.step(s)).collect()
    }
    fn step(&mut self, s: &[i16]) -> Option<Vec<i16>> {
        let rms = (s.iter().map(|x| (*x as f32 / 32768.0).powi(2)).sum::<f32>() / STEP as f32).sqrt();
        self.level = self.level * 0.6 + rms * 0.4;
        let p = self.judge.step(s);
        self.last.push_back(p);
        if self.last.len() > WINDOW {
            self.last.pop_front();
        }
        self.kept.extend_from_slice(s);
        self.quiet = if p > VOICE { 0 } else { self.quiet + 1 };
        if !self.speaking {
            self.idle += 1;
            if self.last.iter().filter(|p| **p > VOICE).count() < BEGIN {
                let most = (LEAD + WINDOW) * STEP;
                if self.kept.len() > most {
                    self.kept.drain(..self.kept.len() - most);
                }
                return None;
            }
            (self.speaking, self.sure) = (true, false);
        }
        self.sure |= self.last.len() >= SYLLABLE && self.last.iter().rev().take(SYLLABLE).sum::<f32>() >= SURE * SYLLABLE as f32;
        if self.sure && p > VOICE {
            self.idle = 0;
        } else {
            self.idle += 1;
        }
        // A noise is given up sooner than a sentence, so that it does not stand in front of the next words.
        let pause = if self.sure { self.pause } else { self.pause.min(steps(500)) };
        if self.quiet >= pause || self.kept.len() >= self.longest { self.take() } else { None }
    }
    /// The phrase so far, if there is one. Also used when the user presses the button instead of pausing.
    pub fn take(&mut self) -> Option<Vec<i16>> {
        let mut p = std::mem::take(&mut self.kept);
        let extra = std::mem::take(&mut self.quiet).saturating_sub(TAIL) * STEP;
        self.last.clear();
        if !std::mem::take(&mut self.speaking) || !std::mem::take(&mut self.sure) {
            return None;
        }
        p.truncate(p.len() - extra.min(p.len()));
        Some(p)
    }
    /// Forgets what was heard so far, for example while NEXUS itself speaks.
    pub fn forget(&mut self) {
        let (pause, longest) = (self.pause, self.longest);
        *self = Self { pause, longest, ..Self::new(0, 0) };
    }
}
/// Whether somebody speaks anywhere in a recording.
pub fn anybody(pcm: &[i16]) -> bool {
    let mut e = Ear::new(1000, usize::MAX / RATE);
    !e.feed(pcm).is_empty() || e.take().is_some()
}
/// 16-bit samples from bytes.
pub fn samples(b: &[u8]) -> Vec<i16> {
    b.as_chunks::<2>().0.iter().map(|c| i16::from_le_bytes(*c)).collect()
}

/// Words that recognition services invent when nobody speaks: thanks for watching, credits of subtitles, the same word
/// without end, and far more words than fit into the time. `ms` is the length of the recording.
pub fn invented(text: &str, ms: usize) -> bool {
    let plain: String = text.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    let words: Vec<&str> = plain.split_whitespace().collect();
    if words.is_empty() {
        return true;
    }
    let flat = words.join(" ");
    const CREDITS: &[&str] = &[
        "thanks for watching", "thank you for watching", "please subscribe", "subscribe to my channel", "like and subscribe", "see you in the next video", "subtitles by", "transcription by", "captions by", "amara org",
        "sous titres realises", "sous titres réalisés", "sous titrage", "merci d avoir regardé", "abonnez vous", "untertitel von", "untertitelung", "vielen dank fürs zuschauen", "gracias por ver el video", "subtítulos realizados",
        "suscríbete", "legendas pela comunidade", "obrigado por assistir", "sottotitoli creati", "sottotitoli e revisione", "ご視聴ありがとうございました", "продолжение следует", "субтитры",
    ];
    if words.len() <= 14 && CREDITS.iter().any(|c| flat.contains(c)) {
        return true;
    }
    // Whisper writes this for a second of silence. Somebody who really says only this in half a second loses little.
    if ms < 1300 && matches!(flat.as_str(), "you" | "thank you" | "bye" | "the" | "so" | "silence" | "music" | "musique" | "blank audio") && ms < 700 {
        return true;
    }
    if matches!(flat.as_str(), "silence" | "blank audio" | "no speech" | "inaudible") {
        return true;
    }
    if words.len() >= 8 && words.iter().collect::<std::collections::HashSet<_>>().len() * 5 <= words.len() {
        return true;
    }
    text.chars().count() > 30 + ms * 38 / 1000
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hear(e: &mut Ear, pcm: &[i16]) -> Vec<Vec<i16>> {
        pcm.chunks(1600).flat_map(|c| e.feed(c)).collect()
    }
    /// The same noise each time.
    fn noise(n: usize, loud: f32) -> Vec<i16> {
        let mut x = 7u64;
        (0..n)
            .map(|_| {
                x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                (((x >> 33) as f32 / (1u64 << 31) as f32 * 2.0 - 1.0) * loud * 32767.0) as i16
            })
            .collect()
    }
    fn voice() -> Vec<i16> {
        samples(&include_bytes!("../tests/voice.pcm")[..])
    }
    #[test]
    fn noise_and_tones_are_not_speech() {
        for loud in [0.003, 0.03, 0.2] {
            assert!(!anybody(&noise(RATE * 6, loud)), "hiss {loud}");
        }
        // The tone NEXUS plays when it begins to listen, and a hum
        for hz in [50.0, 220.0, 880.0f32] {
            let tone: Vec<i16> = (0..RATE * 2).map(|i| ((i as f32 * hz * std::f32::consts::TAU / RATE as f32).sin() * 9000.0) as i16).collect();
            assert!(!anybody(&tone), "tone {hz}");
        }
        assert!(!anybody(&[]) && !anybody(&vec![0; RATE]));
    }
    #[test]
    fn a_voice_becomes_one_phrase_without_the_silence_around_it() {
        let v = voice();
        let mut e = Ear::new(1100, 60);
        let mut all = noise(RATE * 3, 0.002);
        all.extend(&v);
        assert!(hear(&mut e, &all).is_empty() && e.idle() < 700);
        let got = hear(&mut e, &noise(RATE * 2, 0.002));
        assert_eq!(got.len(), 1);
        let (n, most) = (got[0].len(), v.len() + RATE * 9 / 10);
        assert!(n > v.len() * 8 / 10 && n < most, "{n} of {}", v.len());
        assert!(e.idle() > 1500 && !e.speaking());
        // The next phrase is heard as well
        let mut again = v.clone();
        again.extend(noise(RATE * 2, 0.002));
        assert_eq!(hear(&mut e, &again).len(), 1);
    }
    #[test]
    fn the_button_ends_a_phrase_and_what_nexus_says_is_forgotten() {
        let v = voice();
        let mut e = Ear::new(1100, 60);
        hear(&mut e, &v);
        assert!(e.speaking() && e.take().is_some() && e.take().is_none());
        hear(&mut e, &v);
        e.forget();
        assert!(!e.speaking() && e.take().is_none());
        // Someone who never pauses is still written down
        let mut e = Ear::new(1100, 2);
        let long: Vec<i16> = v.iter().chain(&v).chain(&v).copied().collect();
        assert!(hear(&mut e, &long).len() >= 2);
    }
    #[test]
    fn invented_words_are_recognised() {
        for t in ["Thank you for watching!", "Sous-titres réalisés par la communauté d'Amara.org", "[silence]", "", " . ", "ha ha ha ha ha ha ha ha ha ha"] {
            assert!(invented(t, 2000), "{t}");
        }
        assert!(invented("Thank you.", 500) && invented("The quick brown fox jumps over the lazy dog near the river bank", 600));
        for (t, ms) in [("Yes.", 500), ("Thank you.", 1400), ("Merci beaucoup", 900), ("Write a mail to my teacher and thank her for watching the children", 4000), ("Yego", 400), ("Subscribe the office to the newspaper", 2200), ("no no no no", 1500)] {
            assert!(!invented(t, ms), "{t}");
        }
    }
}
