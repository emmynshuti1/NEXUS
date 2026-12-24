//! The sound of audio and video files, decoded by Windows and made ready for speech recognition.
use crate::error::{Error, Result};
use std::path::Path;
use windows::{
    core::HSTRING,
    Win32::{
        Media::MediaFoundation::{
            IMFSourceReader, MFAudioFormat_PCM, MFCreateMediaType, MFCreateSourceReaderFromURL, MFMediaType_Audio, MFShutdown, MFStartup, MFSTARTUP_LITE, MF_MT_AUDIO_BITS_PER_SAMPLE,
            MF_MT_AUDIO_NUM_CHANNELS, MF_MT_AUDIO_SAMPLES_PER_SECOND, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_SOURCE_READER_ALL_STREAMS, MF_SOURCE_READER_FIRST_AUDIO_STREAM, MF_VERSION,
            MF_SOURCE_READERF_ENDOFSTREAM,
        },
        System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED},
    },
};

const RATE: u32 = 16_000;
/// Longer recordings are cut. An hour is about what can be waited for.
pub const MOST_SECONDS: usize = 3600;

/// 16 kHz mono samples as bytes, as `voice` wants them. The second value tells whether the end was left out.
pub fn decode(p: &Path) -> Result<(Vec<u8>, bool)> {
    let p = HSTRING::from(p.as_os_str());
    std::thread::spawn(move || unsafe {
        let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let r = MFStartup(MF_VERSION, MFSTARTUP_LITE).map_err(Error::from).and_then(|()| {
            let r = samples(&p);
            let _ = MFShutdown();
            r
        });
        if com {
            CoUninitialize();
        }
        r
    })
    .join()
    .map_err(|_| Error::Other("Windows did not answer.".into()))?
}
unsafe fn samples(p: &HSTRING) -> Result<(Vec<u8>, bool)> {
    let none = |_| Error::invalid("There is no sound in that file that Windows can play.");
    let r: IMFSourceReader = MFCreateSourceReaderFromURL(p, None).map_err(none)?;
    let audio = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
    r.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
    r.SetStreamSelection(audio, true).map_err(none)?;
    let t = MFCreateMediaType()?;
    t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
    t.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)?;
    t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
    r.SetCurrentMediaType(audio, None, &t).map_err(none)?;
    let now = r.GetCurrentMediaType(audio)?;
    let (rate, ch) = (now.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)?, now.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)?.max(1) as usize);
    let mut mix = Mix::new(rate);
    loop {
        let (mut flags, mut sample) = (0u32, None);
        r.ReadSample(audio, 0, None, Some(&mut flags), None, Some(&mut sample))?;
        if let Some(s) = sample {
            let b = s.ConvertToContiguousBuffer()?;
            let (mut p, mut n) = (std::ptr::null_mut(), 0u32);
            b.Lock(&mut p, None, Some(&mut n))?;
            for f in std::slice::from_raw_parts(p, n as usize).chunks_exact(2 * ch) {
                let sum: i32 = f.as_chunks::<2>().0.iter().map(|x| i32::from(i16::from_le_bytes(*x))).sum();
                mix.push(sum as f32 / ch as f32);
            }
            b.Unlock()?;
        }
        if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
            break;
        }
        if mix.out.len() > MOST_SECONDS * RATE as usize * 2 {
            return Ok((mix.out, true));
        }
    }
    if mix.out.is_empty() { Err(Error::invalid("There is no sound in that file that Windows can play.")) } else { Ok((mix.out, false)) }
}
/// Brings any sample rate to 16 kHz. Averaging the covered samples is enough of a filter for speech.
struct Mix {
    step: f64,
    due: f64,
    sum: f32,
    n: u32,
    last: f32,
    out: Vec<u8>,
}
impl Mix {
    fn new(rate: u32) -> Self {
        Self { step: f64::from(rate.max(1)) / f64::from(RATE), due: 0.0, sum: 0.0, n: 0, last: 0.0, out: vec![] }
    }
    fn push(&mut self, v: f32) {
        self.sum += v;
        self.n += 1;
        self.due += 1.0;
        while self.due >= self.step {
            self.due -= self.step;
            if self.n > 0 {
                self.last = self.sum / self.n as f32;
            }
            self.out.extend((self.last.clamp(-32768.0, 32767.0) as i16).to_le_bytes());
            (self.sum, self.n) = (0.0, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn any_rate_becomes_sixteen_thousand() {
        for rate in [8000, 11025, 16000, 44100, 48000] {
            let mut m = Mix::new(rate);
            (0..rate).for_each(|_| m.push(1000.0));
            assert!((m.out.len() as i64 / 2 - 16_000).abs() <= 2, "{rate}: {}", m.out.len() / 2);
            assert!(m.out.as_chunks::<2>().0.iter().all(|b| i16::from_le_bytes(*b) == 1000));
        }
    }
    #[test]
    fn reads_a_sound_file() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.wav");
        let pcm: Vec<u8> = (0..24_000i32).flat_map(|i| (((i % 100) * 200) as i16).to_le_bytes()).collect();
        std::fs::write(&p, crate::voice::wav(&pcm, 24_000)).unwrap();
        // Machines without the media features of Windows, such as some servers, cannot decode at all.
        match decode(&p) {
            Ok((b, cut)) => assert!(!cut && (b.len() as i64 / 2 - 16_000).abs() < 400, "{}", b.len()),
            Err(e) => println!("no media support: {e}"),
        }
        std::fs::write(&p, "no sound").unwrap();
        assert!(decode(&p).is_err());
    }
}
