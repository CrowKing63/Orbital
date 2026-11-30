use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY};

#[derive(Debug, Clone, Copy)]
pub enum SoundKind {
    Popup,
    Action,
}

pub fn wav_bytes(kind: SoundKind) -> Vec<u8> {
    let (duration_ms, frequency, decay, volume) = match kind {
        SoundKind::Popup => (35u32, 820f64, 55f64, 0.13f64),
        SoundKind::Action => (55u32, 1100f64, 45f64, 0.15f64),
    };
    let sample_rate = 44100u32;
    let count = (sample_rate * duration_ms / 1000) as usize;
    let mut samples = Vec::with_capacity(count);
    for i in 0..count {
        let t = i as f64 / sample_rate as f64;
        let envelope = (-t * decay).exp();
        let value = (t * frequency * std::f64::consts::TAU).sin() * envelope * volume;
        samples.push((value * i16::MAX as f64) as i16);
    }
    let data_len = samples.len() * 2;
    let mut wav = Vec::with_capacity(44 + data_len);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36u32 + data_len as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(data_len as u32).to_le_bytes());
    for sample in samples {
        wav.extend_from_slice(&sample.to_le_bytes());
    }
    wav
}

pub fn play(kind: SoundKind) {
    let wav = wav_bytes(kind);
    let leaked: &'static [u8] = Box::leak(wav.into_boxed_slice());
    let _ = unsafe {
        PlaySoundW(
            windows::core::PCWSTR(leaked.as_ptr() as *const u16),
            None,
            SND_MEMORY | SND_ASYNC,
        )
    };
}
