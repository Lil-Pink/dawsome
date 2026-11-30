//! Decoding a sound file of any supported format (WAV, AIFF and AIFC, FLAC, Ogg Vorbis, MP3)
//! into interleaved 32-bit float frames at the file's own rate.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::ops::Range;
use std::path::Path;

use symphonia::core::audio::sample::Sample;
use symphonia::core::audio::{Audio, AudioBuffer, GenericAudioBufferRef};
use symphonia::core::codecs::audio::well_known::{CODEC_ID_FLAC, CODEC_ID_MP3};
use symphonia::core::codecs::audio::{
    AudioCodecId, AudioCodecParameters, AudioDecoder, AudioDecoderOptions,
};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, Track};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::packet::Packet;
use symphonia::core::units::Duration;
use thiserror::Error;

/// A decoded file: `channels` interleaved values per frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Decoded {
    pub sample_rate: u32,
    pub channels: usize,
    pub samples: Vec<f32>,
}

impl Decoded {
    pub fn frames(&self) -> usize {
        self.samples.len() / self.channels.max(1)
    }
}

/// Why a file could not be decoded.
#[derive(Debug, Error)]
pub enum DecodeError {
    #[error(transparent)]
    Open(#[from] io::Error),
    #[error("{0}")]
    Format(#[from] SymphoniaError),
    #[error("it holds no audio track")]
    NoTrack,
    #[error("it gives no sample rate")]
    NoSampleRate,
    #[error("its channel count changes part way")]
    ChannelsChanged,
    #[error("its header gives no length")]
    NoLength,
    #[error("it does not time its packets in frames")]
    NotInFrames,
    #[error("it is {0}-bit FLAC, and FLAC is read up to 24 bits")]
    TooDeep(u32),
}

/// What a sound file holds, read from its header without decoding it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileInfo {
    pub sample_rate: u32,
    pub channels: usize,
    /// Frames at the file's own rate; `None` when the header does not say (some MP3 files).
    pub frames: Option<u64>,
}

/// The format reader of the file at `path`, its header read. A WAV whose fmt chunk is a size
/// its spec does not give is read through a view with that chunk cut to its first 16 bytes
/// ([`crate::wav_fmt`]).
pub(crate) fn format_reader(path: &Path) -> Result<Box<dyn FormatReader>, DecodeError> {
    let source = MediaSourceStream::new(
        crate::wav_fmt::readable(File::open(path)?)?,
        Default::default(),
    );
    let mut hint = Hint::new();
    if let Some(extension) = path.extension().and_then(|extension| extension.to_str()) {
        hint.with_extension(extension);
    }
    Ok(symphonia::default::get_probe().probe(
        &hint,
        source,
        FormatOptions::default(),
        MetadataOptions::default(),
    )?)
}

/// The first track of `format` that holds audio, and its codec's parameters. FLAC deeper than
/// 24 bits is refused: 0.1.6 refused it, and symphonia 0.6.1 decodes it to wrong values (a 5 s
/// 32-bit file decoded wrong from frame 8192 on, by up to 0.4 of full scale).
pub(crate) fn audio_track(
    format: &dyn FormatReader,
) -> Result<(&Track, &AudioCodecParameters), DecodeError> {
    let (track, params) = format
        .tracks()
        .iter()
        .find_map(|track| Some((track, track.codec_params.as_ref()?.audio()?)))
        .ok_or(DecodeError::NoTrack)?;
    match params.bits_per_sample {
        Some(bits) if params.codec == CODEC_ID_FLAC && bits > 24 => Err(DecodeError::TooDeep(bits)),
        _ => Ok((track, params)),
    }
}

/// The next packet of `format`; `None` at its end, and where the file is cut short part way
/// through a packet, which 0.5 also ended on.
pub(crate) fn next_packet(format: &mut dyn FormatReader) -> Result<Option<Packet>, SymphoniaError> {
    match format.next_packet() {
        Err(SymphoniaError::IoError(error)) if error.kind() == io::ErrorKind::UnexpectedEof => {
            Ok(None)
        }
        packet => packet,
    }
}

/// The decoder of a track's codec, gapless as symphonia makes it; every packet it decodes goes
/// through [`untrimmed`] first.
pub(crate) fn audio_decoder(
    params: &AudioCodecParameters,
) -> Result<Box<dyn AudioDecoder>, DecodeError> {
    let options = AudioDecoderOptions::default();
    Ok(symphonia::default::get_codecs().make_audio_decoder(params, &options)?)
}

/// `packet` with nothing to trim, so every sound decodes to all its frames, an MP3's encoder
/// delay and padding and a Vorbis stream's last packet whole, as 0.5 (with gapless off)
/// decoded them. Why: projects count a sound's frames for clip offsets and markers, and a
/// trimmed decode would move every one. Why not gapless off instead: 0.6's Vorbis decoder then
/// also hands out the first packet's frames after a reset (128 at the start of
/// p45_formats/lossy.ogg), which 0.5 never did and which moves every later frame; gapless on
/// silences that packet, and with no trim that is all it changes.
pub(crate) fn untrimmed(mut packet: Packet) -> Packet {
    packet.trim_start = Duration::ZERO;
    packet.trim_end = Duration::ZERO;
    packet
}

/// The timestamp just past the last frame a decode without trimming gives, when the header
/// says: symphonia times the playable frames from 0 to its frame count, the encoder's padding
/// after them.
pub(crate) fn untrimmed_end(track: &Track) -> Option<i64> {
    i64::try_from(track.num_frames? + u64::from(track.padding.unwrap_or(0))).ok()
}

/// The timestamp of a decode's frame 0: the first frame of the first packet of the track that
/// decodes to audio, less the silence [`info_frame_lead`] puts in front of it; `None` when no
/// packet does. Why read from the packets and not the header: an MP3's decoder hands out its
/// encoder delay, timed from minus it; a Vorbis stream's first packet only primes the overlap
/// (Vorbis I, 4.3.8); and a Vorbis file cut with a start offset (ffmpeg -ss … -c copy) is timed
/// from wherever its granules put it. Every codec's frame 0 is then where its decode begins.
pub(crate) fn origin(
    path: &Path,
    format: &mut dyn FormatReader,
    track: &Track,
    params: &AudioCodecParameters,
) -> Result<Option<i64>, DecodeError> {
    let mut decoder = audio_decoder(params)?;
    let mut lead = None;
    while let Some(packet) = next_packet(format)? {
        if packet.track_id != track.id {
            continue;
        }
        let lead = *lead.get_or_insert_with(|| info_frame_lead(path, params.codec, &packet));
        let ts = packet.pts.get();
        match decoder.decode(&untrimmed(packet)) {
            Ok(buffer) if buffer.frames() > 0 => return Ok(Some(ts - lead as i64)),
            Ok(_) | Err(SymphoniaError::DecodeError(_)) => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(None)
}

/// How far [`info_frame_lead`] looks for the Info frame, past the file's ID3v2 tags.
const INFO_FRAME_REACH: u64 = 64 * 1024;

/// The silent frames 0.1.6 decoded in front of `first`, the first packet of an MP3 track: one
/// MPEG frame's (1152, 576 for MPEG-2 and 2.5) when the frame symphonia 0.6 read before it as
/// the Info tag is CRC-protected (protection bit 0) with CRC bytes not both zero, else none.
/// Why: symphonia 0.5 took a tag frame's side information to start right after the 4-byte
/// header and wanted it all zero, so the two CRC bytes there failed it; it decoded the frame as
/// audio, all silence (its part2_3_lengths are 0). 0.6 reads the side information after the CRC
/// and drops the frame. Projects count 0.1.6's frames, so a decode keeps them. The Info frame is
/// found in the file as a Layer III frame holding "Info" or "Xing" after its side information,
/// zeros from its CRC to the tag, that ends where `first`'s bytes begin.
pub(crate) fn info_frame_lead(path: &Path, codec: AudioCodecId, first: &Packet) -> u64 {
    if codec != CODEC_ID_MP3 {
        return 0;
    }
    let Ok(window) = after_id3v2(path) else {
        return 0;
    };
    for at in 0..window.len().saturating_sub(3) {
        if !matches!(&window[at..at + 4], b"Info" | b"Xing") {
            continue;
        }
        for side in [9, 17, 32] {
            let Some(header) = at.checked_sub(4 + side) else {
                continue;
            };
            let bytes: [u8; 4] = window[header..header + 4].try_into().expect("4 bytes");
            let Some((length, frame_side, frames)) = layer3(bytes) else {
                continue;
            };
            let end = header + length;
            if frame_side != side || window.get(end..end + first.data.len()) != Some(&*first.data) {
                continue;
            }
            let protected = bytes[1] & 1 == 0;
            let silent = protected
                && window[header + 4..header + 6] != [0, 0]
                && window[header + 6..at].iter().all(|&byte| byte == 0);
            return if silent { frames } else { 0 };
        }
    }
    0
}

/// Up to [`INFO_FRAME_REACH`] bytes of the file at `path` from the end of its ID3v2 tags.
fn after_id3v2(path: &Path) -> io::Result<Vec<u8>> {
    let mut file = File::open(path)?;
    let mut start = 0;
    loop {
        let mut head = [0u8; 10];
        file.seek(SeekFrom::Start(start))?;
        if file.read_exact(&mut head).is_err() || &head[..3] != b"ID3" {
            break;
        }
        let size = head[6..]
            .iter()
            .fold(0, |size, &byte| size << 7 | u64::from(byte & 0x7F));
        let footer = if head[5] & 0x10 != 0 { 10 } else { 0 };
        start += 10 + size + footer;
    }
    file.seek(SeekFrom::Start(start))?;
    let mut window = Vec::new();
    file.take(INFO_FRAME_REACH).read_to_end(&mut window)?;
    Ok(window)
}

/// An MPEG audio Layer III frame header's frame length in bytes, side information length and
/// frames it decodes to (ISO/IEC 11172-3 and 13818-3; MPEG-2.5 as MPEG-2 at a quarter rate).
fn layer3([sync, one, two, three]: [u8; 4]) -> Option<(usize, usize, u64)> {
    const KBPS: [[u32; 15]; 2] = [
        [
            0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
        ],
        [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160],
    ];
    // 3: MPEG-1, 2: MPEG-2, 0: MPEG-2.5, 1 reserved; layer bits 1: Layer III.
    let version = (one >> 3) & 3;
    if sync != 0xFF || one & 0xE0 != 0xE0 || version == 1 || (one >> 1) & 3 != 1 {
        return None;
    }
    let mpeg1 = version == 3;
    let kbps = *KBPS[usize::from(!mpeg1)].get(usize::from(two >> 4))?;
    let rate = [44_100u32, 48_000, 32_000].get(usize::from((two >> 2) & 3))?
        >> match version {
            3 => 0,
            2 => 1,
            _ => 2,
        };
    if kbps == 0 {
        return None;
    }
    let frames = if mpeg1 { 1152 } else { 576 };
    let length = frames / 8 * kbps * 1000 / rate + u32::from((two >> 1) & 1);
    let side = match (mpeg1, three >> 6 == 3) {
        (true, true) => 17,
        (true, false) => 32,
        (false, true) => 9,
        (false, false) => 17,
    };
    Some((length as usize, side, u64::from(frames)))
}

/// Reads the header of the file at `path`: its rate, channel count and length. The length
/// counts from the decode's frame 0 ([`origin`]), so it reads the packets up to the first that
/// decodes to audio.
pub fn probe(path: &Path) -> Result<FileInfo, DecodeError> {
    let mut format = format_reader(path)?;
    let (track, params) = audio_track(&*format)?;
    let (track, params) = (track.clone(), params.clone());
    let origin = origin(path, &mut *format, &track, &params)?;
    Ok(FileInfo {
        sample_rate: params.sample_rate.ok_or(DecodeError::NoSampleRate)?,
        channels: params
            .channels
            .as_ref()
            .map_or(1, |layout| layout.count())
            .max(1),
        frames: untrimmed_end(&track)
            .zip(origin)
            .and_then(|(end, origin)| u64::try_from(end - origin).ok()),
    })
}

/// Decodes the first audio track of the file at `path`.
///
/// Integer PCM is scaled by 2^-(bits-1), so a full-scale value maps to ±1.0; floats are kept as
/// they are. A packet the decoder reports as corrupt is skipped, as one bad frame should not
/// cost the whole file. The silence [`info_frame_lead`] gives comes first.
pub fn decode(path: &Path) -> Result<Decoded, DecodeError> {
    let mut format = format_reader(path)?;
    let (track, params) = audio_track(&*format)?;
    let track_id = track.id;
    let codec = params.codec;
    let sample_rate = params.sample_rate.ok_or(DecodeError::NoSampleRate)?;
    let mut channels = params.channels.as_ref().map(|layout| layout.count());
    let mut decoder = audio_decoder(params)?;
    let mut samples = Vec::new();
    let mut lead = None;
    while let Some(packet) = next_packet(&mut *format)? {
        if packet.track_id != track_id {
            continue;
        }
        let lead = *lead.get_or_insert_with(|| info_frame_lead(path, codec, &packet));
        let buffer = match decoder.decode(&untrimmed(packet)) {
            Ok(buffer) => buffer,
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(error) => return Err(error.into()),
        };
        let count = buffer.spec().channels().count();
        if *channels.get_or_insert(count) != count {
            return Err(DecodeError::ChannelsChanged);
        }
        if samples.is_empty() && buffer.frames() > 0 {
            samples.resize(lead as usize * count, 0.0);
        }
        append(&buffer, &mut samples);
    }
    Ok(Decoded {
        sample_rate,
        channels: channels.unwrap_or(1).max(1),
        samples,
    })
}

/// 2^-n, exact in f32 for the depths used here.
fn scale(bits: i32) -> f32 {
    0.5f32.powi(bits)
}

/// Appends `buffer` interleaved, as f32.
fn append(buffer: &GenericAudioBufferRef<'_>, out: &mut Vec<f32>) {
    out.reserve(buffer.frames() * buffer.spec().channels().count());
    each_value(buffer, 0..buffer.frames(), |_, value| out.push(value));
}

/// Gives `put` the channel and the f32 value of every sample of `frames` of `buffer`, frame by
/// frame, by the rules [`decode`] states. The one place a decoded sample becomes an f32, so a
/// file streamed from disk plays the values of the same file decoded into memory.
pub(crate) fn each_value(
    buffer: &GenericAudioBufferRef<'_>,
    frames: Range<usize>,
    put: impl FnMut(usize, f32),
) {
    match buffer {
        GenericAudioBufferRef::F32(buffer) => visit(buffer, frames, put, |value| value),
        GenericAudioBufferRef::F64(buffer) => visit(buffer, frames, put, |value| value as f32),
        GenericAudioBufferRef::S8(buffer) => {
            visit(buffer, frames, put, |v| f32::from(v) * scale(7))
        }
        GenericAudioBufferRef::S16(buffer) => {
            visit(buffer, frames, put, |v| f32::from(v) * scale(15))
        }
        GenericAudioBufferRef::S24(buffer) => {
            visit(buffer, frames, put, |v| v.inner() as f32 * scale(23));
        }
        GenericAudioBufferRef::S32(buffer) => visit(buffer, frames, put, |v| v as f32 * scale(31)),
        // Unsigned PCM is centered on half its range.
        GenericAudioBufferRef::U8(buffer) => {
            visit(buffer, frames, put, |v| {
                (i32::from(v) - 0x80) as f32 * scale(7)
            });
        }
        GenericAudioBufferRef::U16(buffer) => {
            visit(buffer, frames, put, |v| {
                (i32::from(v) - 0x8000) as f32 * scale(15)
            });
        }
        GenericAudioBufferRef::U24(buffer) => visit(buffer, frames, put, |v| {
            (v.inner() as i32 - 0x80_0000) as f32 * scale(23)
        }),
        GenericAudioBufferRef::U32(buffer) => visit(buffer, frames, put, |v| {
            (i64::from(v) - 0x8000_0000) as f32 * scale(31)
        }),
    }
}

fn visit<S: Sample>(
    buffer: &AudioBuffer<S>,
    frames: Range<usize>,
    mut put: impl FnMut(usize, f32),
    convert: impl Fn(S) -> f32,
) {
    let channels = buffer.spec().channels().count();
    for frame in frames {
        for channel in 0..channels {
            let value = buffer.plane(channel).map_or(S::MID, |plane| plane[frame]);
            put(channel, convert(value));
        }
    }
}

#[cfg(test)]
mod tests {
    use hound::{SampleFormat, WavSpec, WavWriter};

    use super::*;

    fn temp_path(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("dawsome-media-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir.join(name)
    }

    fn fixture(name: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures")
            .join(name)
    }

    // Every fixture sound decodes to exactly what the WAV reader the project used before gives.
    #[test]
    fn fixture_wavs_decode_bit_for_bit_like_the_wav_reader() {
        for name in [
            "impulse.wav",
            "ramp4.wav",
            "hold2000.wav",
            "sine1k_48k.wav",
            "sine3k_48k.wav",
        ] {
            let path = fixture(name);
            let decoded = decode(&path).expect("decodes");
            let mut reader = hound::WavReader::open(&path).expect("opens");
            let spec = reader.spec();
            let expected: Vec<f32> = reader
                .samples::<f32>()
                .collect::<Result<_, _>>()
                .expect("reads");
            assert_eq!(decoded.sample_rate, spec.sample_rate, "{name}");
            assert_eq!(decoded.channels, 1, "{name}");
            let same = decoded
                .samples
                .iter()
                .zip(&expected)
                .all(|(a, b)| a.to_bits() == b.to_bits());
            assert!(same && decoded.samples.len() == expected.len(), "{name}");
        }
    }

    // 16- and 24-bit integers scale by 2^-15 and 2^-23: 16384 is 0.5, -32768 is -1.0,
    // 4194304 is 0.5 at 24 bits. Stereo stays interleaved.
    #[test]
    fn integer_pcm_scales_to_plus_minus_one() {
        for (bits, values, expected) in [
            (
                16,
                vec![16_384, -32_768, 1],
                vec![0.5, -1.0, 1.0 / 32_768.0],
            ),
            (
                24,
                vec![4_194_304, -8_388_608, 1],
                vec![0.5, -1.0, 1.0 / 8_388_608.0],
            ),
        ] {
            let path = temp_path(&format!("int{bits}.wav"));
            let spec = WavSpec {
                channels: 1,
                sample_rate: 22_050,
                bits_per_sample: bits,
                sample_format: SampleFormat::Int,
            };
            let mut writer = WavWriter::create(&path, spec).expect("creates");
            for value in values {
                writer.write_sample(value).expect("writes");
            }
            writer.finalize().expect("finalizes");
            let decoded = decode(&path).expect("decodes");
            assert_eq!(decoded.sample_rate, 22_050);
            assert_eq!(decoded.samples, expected, "{bits} bits");
        }
        let path = temp_path("stereo.wav");
        let spec = WavSpec {
            channels: 2,
            sample_rate: 44_100,
            bits_per_sample: 32,
            sample_format: SampleFormat::Float,
        };
        let mut writer = WavWriter::create(&path, spec).expect("creates");
        for value in [0.25f32, -0.5, 0.75, 1.0] {
            writer.write_sample(value).expect("writes");
        }
        writer.finalize().expect("finalizes");
        let decoded = decode(&path).expect("decodes");
        assert_eq!((decoded.channels, decoded.frames()), (2, 2));
        assert_eq!(decoded.samples, [0.25, -0.5, 0.75, 1.0]);
    }

    /// p11_expected.json, the instrument sets' known answers (gen_p11_expected.py).
    fn p11_expected() -> serde_json::Value {
        let text = std::fs::read_to_string(fixture("p11_expected.json")).expect("p11_expected");
        serde_json::from_str(&text).expect("parses")
    }

    // Known answers (gen_p11_expected.py's set "formats", its sounds written from their specs):
    // each decodes to its rate, channels and values, bit for bit, and a sound whose fmt chunk
    // has a size its spec does not give (20 bytes, float or PCM) decodes as its 16-byte twin.
    #[test]
    fn sounds_in_the_forms_real_libraries_write_decode_to_their_values() {
        let formats = &p11_expected()["formats"];
        let dir = fixture(formats["dir"].as_str().expect("dir"));
        for (name, want) in formats["sounds"].as_object().expect("sounds") {
            let decoded = decode(&dir.join(name)).unwrap_or_else(|error| panic!("{name}: {error}"));
            assert_eq!(
                u64::from(decoded.sample_rate),
                want["rate"].as_u64().expect("rate"),
                "{name}"
            );
            assert_eq!(
                decoded.channels as u64,
                want["channels"].as_u64().expect("channels"),
                "{name}"
            );
            let values: Vec<u32> = want["values"]
                .as_array()
                .expect("values")
                .iter()
                .map(|v| (v.as_f64().expect("a value") as f32).to_bits())
                .collect();
            let got: Vec<u32> = decoded.samples.iter().map(|v| v.to_bits()).collect();
            assert_eq!(got, values, "{name}");
        }
        for pair in formats["twins"].as_array().expect("twins") {
            let [a, b] = [0, 1].map(|i| dir.join(pair[i].as_str().expect("a name")));
            assert_eq!(decode(&a).expect("decodes"), decode(&b).expect("decodes"));
        }
    }

    #[test]
    fn a_missing_or_foreign_file_is_an_error() {
        assert!(matches!(
            decode(Path::new("/nonexistent/x.wav")),
            Err(DecodeError::Open(_))
        ));
        let text = temp_path("not-audio.wav");
        std::fs::write(&text, b"plain text, not audio").expect("writes");
        assert!(decode(&text).is_err());
    }
}
