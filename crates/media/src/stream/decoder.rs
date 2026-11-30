//! The decoder a stream's reader thread runs: symphonia, positioned by exact frame. Why our own
//! and not creek's: creek's seeks by a time in seconds, which lands one frame early wherever
//! frame / rate · rate does not come back to the frame in f64 (1434 of 44100, among others).
//! Every format decoded here times its packets in frames, so a seek by timestamp is exact.
//! Frames count as a decode without trimming gives them (crate::decode's), timestamps from the
//! decode's frame 0 (crate::decode::origin): the first frame of the first packet that decodes
//! to audio, less the silence 0.1.6 decoded before a CRC-protected MP3's first packet.

use std::path::PathBuf;

use creek::{DataBlock, Decoder, FileInfo};
use symphonia::core::codecs::audio::{AudioCodecId, AudioDecoder};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatReader, SeekMode, SeekTo};
use symphonia::core::units::{TimeBase, Timestamp};

use crate::decode::{
    audio_decoder, audio_track, each_value, format_reader, info_frame_lead, next_packet, untrimmed,
    untrimmed_end, DecodeError,
};

/// Frames a seek decodes before its frame, the file's first packet being nearer. Why: the
/// packet decoded first after a reset lacks what it builds on from the one before (a Vorbis
/// packet then gives no frames, it only primes the overlap; an MP3 frame whose main data begins
/// in the frames before decodes wrong), so landing on the frame's own packet gave cut.ogg
/// seeked at 1 1023 frames of silence and crc.mp3 at 4000 wrong frames, whenever creek's
/// reader thread came to the seek from the end of the file. 8192 frames hold
/// several packets of every codec decoded here, and more than an MP3 frame's main data can
/// reach back (511 bytes: under 7000 frames at the lowest bit rates).
const PREROLL_FRAMES: u64 = 8192;

pub struct FrameDecoder {
    path: PathBuf,
    reader: Box<dyn FormatReader>,
    /// The reader gave the end of the file or its last packet. Why kept: symphonia's FLAC
    /// reader (0.5 and 0.6) seeked after its end gives the rest of the file as one packet,
    /// which decodes to its first block alone, so a seek then opens the file again.
    ended: bool,
    decoder: Box<dyn AudioDecoder>,
    track: u32,
    codec: AudioCodecId,
    /// The silent frames before the first packet (crate::decode::info_frame_lead), read from
    /// it as the stream opens.
    lead: Option<u64>,
    /// The timestamp of frame 0.
    origin: i64,
    /// The timestamp of the last playable frame: symphonia 0.6 refuses a seek past it, into an
    /// encoder's padding, and the packet that holds it holds the padding too.
    last_ts: i64,
    frames: u64,
    channels: usize,
    block_size: usize,
    /// The next frame to hand out.
    playhead: u64,
    /// The last packet decoded, as f32 per channel; its first frame is file frame
    /// `pending_start`.
    pending: Vec<Vec<f32>>,
    pending_start: u64,
}

impl FrameDecoder {
    fn pending_end(&self) -> u64 {
        self.pending_start + self.pending.first().map_or(0, Vec::len) as u64
    }

    /// The file opened again, read from its start.
    fn reopen(&mut self) -> Result<(), SymphoniaError> {
        self.reader = format_reader(&self.path).map_err(|error| match error {
            DecodeError::Open(error) => SymphoniaError::IoError(error),
            DecodeError::Format(error) => error,
            _ => SymphoniaError::DecodeError("the file changed while it played"),
        })?;
        Ok(())
    }

    /// Decodes the next packet of the track into `pending` and returns its timestamp; `None`
    /// at the end of the file. A packet the decoder reports as corrupt is skipped, as
    /// [`crate::decode`] skips it.
    fn next_packet(&mut self) -> Result<Option<i64>, SymphoniaError> {
        loop {
            let Some(packet) = next_packet(&mut *self.reader)? else {
                self.ended = true;
                return Ok(None);
            };
            if packet.track_id != self.track {
                continue;
            }
            if self.lead.is_none() {
                self.lead = Some(info_frame_lead(&self.path, self.codec, &packet));
            }
            let pts = packet.pts.get();
            let buffer = match self.decoder.decode(&untrimmed(packet)) {
                Ok(buffer) => buffer,
                Err(SymphoniaError::DecodeError(_)) => continue,
                Err(error) => return Err(error),
            };
            if buffer.spec().channels().count() != self.channels {
                return Err(SymphoniaError::DecodeError(
                    "the channel count changes part way",
                ));
            }
            for plane in &mut self.pending {
                plane.clear();
            }
            let pending = &mut self.pending;
            each_value(&buffer, 0..buffer.frames(), |channel, value| {
                pending[channel].push(value);
            });
            self.pending_start = u64::try_from(pts - self.origin).unwrap_or(0);
            // The reader read to the end to give the last packet.
            self.ended |= self.pending_end() >= self.frames;
            return Ok(Some(pts));
        }
    }
}

impl Decoder for FrameDecoder {
    type T = f32;
    type AdditionalOpts = ();
    type FileParams = ();
    type OpenError = DecodeError;
    type FatalError = SymphoniaError;

    const DEFAULT_BLOCK_SIZE: usize = 8192;
    const DEFAULT_NUM_CACHE_BLOCKS: usize = 2;
    const DEFAULT_NUM_LOOK_AHEAD_BLOCKS: usize = 8;

    fn new(
        file: PathBuf,
        start_frame: usize,
        block_size: usize,
        _: (),
    ) -> Result<(Self, FileInfo<()>), DecodeError> {
        let reader = format_reader(&file)?;
        let path = file.clone();
        let (track, params) = audio_track(&*reader)?;
        let rate = params.sample_rate.ok_or(DecodeError::NoSampleRate)?;
        // creek plans its blocks from the length, so a header that does not give it, or times
        // packets other than in frames, cannot stream (the clip loads into memory instead).
        let end = untrimmed_end(track).ok_or(DecodeError::NoLength)?;
        if track
            .time_base
            .is_some_and(|base| Some(base) != TimeBase::try_new(1, rate))
        {
            return Err(DecodeError::NotInFrames);
        }
        let channels = params
            .channels
            .as_ref()
            .map_or(1, |layout| layout.count())
            .max(1);
        let decoder = audio_decoder(params)?;
        let codec = params.codec;
        let last_ts = track
            .num_frames
            .and_then(|frames| i64::try_from(frames).ok())
            .map_or(i64::MAX, |frames| frames - 1);
        let mut decoder = Self {
            track: track.id,
            codec,
            lead: None,
            origin: 0,
            last_ts,
            path,
            reader,
            ended: false,
            decoder,
            frames: u64::MAX,
            channels,
            block_size,
            playhead: 0,
            pending: vec![Vec::new(); channels],
            pending_start: 0,
        };
        // Frame 0 is crate::decode::origin's: the first packet that decodes to audio, which
        // stays pending, with the silence before it.
        let first = loop {
            match decoder.next_packet()? {
                Some(pts) if !decoder.pending[0].is_empty() => break pts,
                Some(_) => {}
                None => return Err(DecodeError::NoLength),
            }
        };
        let lead = decoder.lead.unwrap_or(0);
        decoder.origin = first - lead as i64;
        decoder.pending_start = lead;
        decoder.frames = u64::try_from(end - decoder.origin).map_err(|_| DecodeError::NoLength)?;
        decoder.ended |= decoder.pending_end() >= decoder.frames;
        let info = FileInfo {
            params: (),
            num_frames: usize::try_from(decoder.frames).unwrap_or(usize::MAX),
            num_channels: u16::try_from(channels).unwrap_or(u16::MAX),
            sample_rate: Some(rate),
        };
        if start_frame != 0 {
            decoder.seek(start_frame)?;
        }
        Ok((decoder, info))
    }

    fn seek(&mut self, frame: usize) -> Result<(), SymphoniaError> {
        let frame = (frame as u64).min(self.frames);
        self.playhead = frame;
        // The end needs no packet: what is pending stays, for a seek back.
        if (self.pending_start..self.pending_end()).contains(&frame) || frame == self.frames {
            return Ok(());
        }
        // A frame less than a block past the packet last decoded (where the reader is) is
        // decoded up to, not seeked to. Why: symphonia's MP3 reader seeking forward hands the
        // decoder only the frames it parses on the way, so a frame whose main data begins in one
        // read before decodes wrong (p45's lossy.mp3 opened at 1152, once the open had read its
        // first packet: silence).
        let ahead = frame.checked_sub(self.pending_end());
        if !self.ended && ahead.is_some_and(|ahead| ahead < self.block_size as u64) {
            return Ok(());
        }
        for plane in &mut self.pending {
            plane.clear();
        }
        self.pending_start = frame;
        // The decoder starts PREROLL_FRAMES before the frame, or at the file's start when its
        // first packet is nearer, as the open decodes it; `decode` drops the frames before.
        let back = frame.saturating_sub(PREROLL_FRAMES);
        let from_start = back <= self.lead.unwrap_or(0);
        if std::mem::take(&mut self.ended) || from_start {
            self.reopen()?;
        }
        // An accurate seek lands on the packet that holds `back` or one before it. A seek the
        // reader refuses (symphonia 0.6's Ogg reader inside its last page) reads from the start
        // instead: about 400 ms on a 10-minute Vorbis file (2-3 ms in 0.1.6), on creek's reader
        // thread, where the open's own seek runs too; live playback plays silence for that time.
        if !from_start {
            let to = SeekTo::Timestamp {
                ts: Timestamp::new(
                    (i64::try_from(back).unwrap_or(i64::MAX) + self.origin).min(self.last_ts),
                ),
                track_id: self.track,
            };
            match self.reader.seek(SeekMode::Accurate, to) {
                Ok(_) => {}
                Err(SymphoniaError::SeekError(_)) => self.reopen()?,
                Err(error) => return Err(error),
            }
        }
        self.decoder.reset();
        Ok(())
    }

    /// Fills `block` with the next `block_size` frames, fewer only at the end of the file. Why
    /// whole blocks even where the file falls short of its header: creek places each block
    /// `block_size` frames after the one before, so a short one would shift every later frame.
    fn decode(&mut self, block: &mut DataBlock<f32>) -> Result<(), SymphoniaError> {
        let mut filled = 0;
        while filled < self.block_size && self.playhead < self.frames {
            let room = self.block_size - filled;
            let to_end = usize::try_from(self.frames - self.playhead).unwrap_or(usize::MAX);
            if self.playhead >= self.pending_end() {
                if self.next_packet()?.is_some() {
                    continue;
                }
                // The file holds fewer frames than its header says: silence up to its length.
                silence(block, room.min(to_end));
                self.playhead += room.min(to_end) as u64;
                break;
            }
            if self.playhead < self.pending_start {
                // The reader skipped past the playhead: silence keeps later frames in place.
                let gap = usize::try_from(self.pending_start - self.playhead)
                    .map_or(room, |gap| gap.min(room));
                silence(block, gap);
                filled += gap;
                self.playhead += gap as u64;
                continue;
            }
            let from = (self.playhead - self.pending_start) as usize;
            let count = room.min(to_end).min(self.pending[0].len() - from);
            for (plane, pending) in block.block.iter_mut().zip(&self.pending) {
                plane.extend_from_slice(&pending[from..from + count]);
            }
            filled += count;
            self.playhead += count as u64;
        }
        Ok(())
    }

    fn current_frame(&self) -> usize {
        usize::try_from(self.playhead).unwrap_or(usize::MAX)
    }
}

#[cfg(test)]
mod tests;

/// Appends `frames` silent frames to every channel of `block`.
fn silence(block: &mut DataBlock<f32>, frames: usize) {
    for plane in &mut block.block {
        plane.resize(plane.len() + frames, 0.0);
    }
}
