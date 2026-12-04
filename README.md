# Dawsome
<img width="1600" height="847" alt="main-window-2026-11-11-defaults" src="https://github.com/user-attachments/assets/69890a7c-a248-45ac-9f10-756931985100" />





Dawsome is a free, open-source music making software for Linux and Windows. It's pattern focused: you build short loops in a step grid and a piano roll, drop them on a playlist to make a song, mix it, and export it. It's written in Rust, it's small, and it comes with its own instruments and a bundled synth, so you can start making a beat without missing a BEAT (bud-um-tiss).

To be completely transparent, this was mainly agentically coded, human tested.

Dawsome is not affiliated with Dawesome, the plugin company.

## What you can do with it

Open it, drag a drum from the Library onto the rack, click some steps, and you have a beat. Double-click an instrument to play it from your computer keyboard (Tab is the sustain pedal) or a MIDI, and draw or record notes into the piano roll. Make a few patterns, switch to Song mode, lay them out on the playlist, make a song or two.

Some of the features that I think are kinda nice:

- **Jam Sesh.** Need some inspiration? Start a Jam to lay down some drums, chords, or melody to play to!
- **Create set patterns while also allowing for unique adjustments.** Put the same pattern on the playlist five times, edit one copy, all five change. If you want to change a note on copy 4, one click unlinks it from the main pattern and vise-versa.


- **A reactive piano roll.** Play any instrument, sample, or plug-in channel on the piano roll with real time input feedback. Keyboard is automatically set up as your MIDI with keys set to match a keyboard.


- **Drag and drop audio clip imports and audio clip/sample editing.** Drag a sound file from your file manager straight onto a track. Trim it, stretch it to fit, pitch it, and open it in the sample editor to crop, fade, reverse or normalize it, without touching the original file. (Finer adjustments and sample tuning will be added in the future.)
  
- **Recording in loops.** Hit record in Pattern mode and your notes land in the pattern as it loops. In Song mode a take grows as you play, if you feel like recording in one take. And if you were just noodling and played something good, Capture (Ctrl+Shift+R) turns the last 30 seconds into notes after the fact.
- **Piano roll helpers.** Chord, arpeggiate, strum, and a preset browser for plugin patches.
- **Swing.** Each pattern gets its own swing knob at the top of the channel rack, from straight (50%) up to 75%, and it nudges every second 16th note late for that shuffle feel. What you hear is what you export, WAV, stems and MIDI files included. Quantize in the piano roll has a swing setting too, and it previews where your notes will land before you commit (the originals stay as faint ghosts until you hit Quantize).
- **Time signatures.** 4/4 isn't the only option anymore: set 3/4, 6/8, 7/8, 12/8 or anything up to 24 beats right next to the tempo, give a single pattern a signature of its own, or change the signature partway through the song from the playlist's ruler. The step grid, the piano roll and playlist grids, the metronome and the count-in all follow it, and MIDI and DAWproject exports carry the changes over.
- **A mixer.** Right-click a channel, pick "Mixer insert…", and it gets its own strip with a three-band EQ, delay, reverb, a compressor and a saturator ready to go. Its slots also take a filter, distortion, chorus, flanger, phaser, gate and stereo width (thirteen built-in effects in all, counting the limiter on the master).
- **Sample chopping.** Chop a loop at every beat with one shortcut, or open it in the sample editor and hit Find hits to have Dawsome mark the drum hits for you. From there you can split the clip at those marks, or press Slice to keys: every slice lands on its own key, and you get a pattern that replays the loop, ready to shuffle around in the piano roll.
- **Tempo of a loop.** Double-click an audio clip and Dawsome tells you its tempo. One button stretches the loop to fit your song, another sets your song to the loop's tempo.
- **Meters.** Press 7 to see how loud your song is (the LUFS number streaming services go by), how high its peaks get, and a spectrum of the mix. Every WAV or MP3 export shows you the same numbers when it's done.
- **Native Synth Plugin.** Dawsome Synth sits at the top of the Library's plugins: two oscillators, unison, a filter with its own envelope, an LFO and glide, all as knobs in one window. It comes with eight presets to start from (leads, basses, a pad, a pluck and more), and you can save your own sounds and load them into any project.
- **Plugins.** CLAP and VST3 instruments and effects both work, their windows open in Dawsome. Plugins without a window of their own get a generated one with every parameter automatable.
- **Virtual instruments in the box.** Two upright pianos (Upright Piano and Upright Knight), four electric pianos (Electric Piano, Dreamy EP, Turismo EP and Reed Piano), three basses, acoustic and electric guitar, organ, two pads, strings, marimba and two drum kits, all made by me or public domain (CC0), plus Surge XT as a bundled synth. Bring your own SFZ instruments and sample folders.
- **Easy to use UI windows** - All UI windows are toggleable and adjustable. Creating an easy to use and easy to digest audio workstation. (Some of this UI is intended to cleaned up in the future, some small things bother me about it) 
- **Export anywhere.** WAV (16, 24 or 32-bit float), MP3, MIDI, stems, and DAWproject so a song can move to another program if needed.
- **A nice little Help guide** inside the app (F1) that walks through the entire app, with pictures :)
  

## How to Use/ Install

Grab the zip for your system from the Releases page, unpack it anywhere, and run `dawsome-app`.

On Linux there's a `scripts/install.sh` in the source if you'd rather have it in your menu.

The Windows build is cross-compiled from Linux and tested by hand on a mid-range Windows laptop (Intel Core Ultra 5 226V, Intel Arc 130V integrated graphics, 16 GB of memory). If anything is off on Windows builds, let me know and I will address it.

The full reference, every panel and setting, is in [docs/manual.md](docs/manual.md).

## What's missing (and what's next)

Compared to the paid DAWs, Dawsome still lacks: loops that follow the song's tempo on their own, a clip launcher, take comping, VST2, or a Mac build. Most of that is coming, though probably not MacOS and definitely not VST2 (Steinberg no longer licenses it to anyone).

Roughly in the order I plan to add these features:

1. 
2. **Loops that follow the song**, so a dropped loop fits the tempo on its own and keeps up when you change it.
3. **Finer, precision sample editing.**
4. **Take comping.**
5. **A clip launcher** for playing live.
6. **macOS**, if I get my hands on a Mac or receive outside help.

`CONTRIBUTING.md` has the build and the one check command that runs everything. [docs/architecture.md](docs/architecture.md) maps the code: what each crate owns, which crates depend on which, and what each library is for. Effects would be nice first contributions (an effect is one type implementing one trait, and there are two Airwindows ports to copy from) and anything on the list above. If you find a bug, one line with what you did, what you expected, and what happened is plenty.

## License

The programs are GPL-3.0-or-later. Every sound that ships is CC0. Surge XT keeps its own license and its source is attached to every release. `licenses/NOTICES.txt` has the license text of every library built in.

What you make with Dawsome is yours.
