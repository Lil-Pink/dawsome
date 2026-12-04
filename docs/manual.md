# Dawsome

The reference for Dawsome 0.1.92: every panel, gesture and setting. The README is the short introduction.

Dawsome is a pattern-based digital audio workstation for Linux and Windows. Program beats in the
channel rack, write melodies in the piano roll, arrange patterns, audio and automation in the
playlist, and mix through inserts, sends and effects. It hosts CLAP and VST® 3 plugins, records
audio and MIDI, and renders the same audio from the command line that it plays in the window. It
is free software under the GNU General Public License, version 3 or later.

Dawsome is not affiliated with Dawesome, the plugin maker, whose name sounds the same.

## Features

- **Channel rack**: sampler channels with a step grid (a step is a 16th note, so a bar holds 16
  steps in 4/4, 12 in 3/4 and 6/8; see **Time signature**), volume and pan, patterns of 1 bar
  up to the most the rack's 512 steps hold (32 bars of 4/4, 42 of 3/4), each with its own swing
  (see **Swing**); plugin instruments (CLAP or VST3) as channels. A channel that plays notes
  starts at −5 dB, so a few notes together stay clear of the master; audio
  and input channels start at 0 dB. The unlit steps alternate two dark tones by beat, with a
  soft line between the beat groups; a muted channel's light (left of its name) is a ring, a
  heard one's a green dot, as a track's and a mixer strip's are. Its header reads, left to right,
  "Channel Rack", the pattern's **Swing** (its knob and readout) and its **Bars** (− the count
  +). The steps stand in groups a beat wide: four for a quarter-note beat (3/4, 4/4), two for
  an eighth (6/8, 7/8), one for a sixteenth (then with no gap between them); **+ Instrument…** stands under the last channel row, in line with the channels' names,
  as words alone, as **+ Track** stands under the tracks.
- **Piano roll**: draw, move, resize and delete notes, a velocity lane, selections, duplicate,
  snap and zoom, the other channels' notes shown faintly; a sample plays at the pitch of its key.
  Selection and editing: click, Shift+click and box selection, arrows to transpose and nudge,
  copy, cut and paste, and a notes menu (the strip's Notes button, or right-click, which also
  holds Cut, Copy, Paste, Duplicate and Delete) with Quantize
  (grid, strength, swing, starts or ends), Chord, Arpeggiate, Strum, Up and Down a scale step,
  Chop, Glue, Legato, Reverse, Invert and Humanize (the menu's rows scroll when the window is
  shorter than they are); velocity
  painted across stems or drawn as a ramp (Alt); a scale chooser that shades the keys outside it
  and folds the rows; the notes you play live (keyboard, MIDI) shown as they sound, and a
  take's light while recording them.
  - **Chord…** (Notes menu) makes each selected note (with none selected, every note of the
    channel that starts inside the pattern) the root of a chord. **In key** stacks scale notes on it: Triad, Seventh, Sus2,
    Sus4, Add9 or Sixth, in the roll's Scale when one is chosen, else the project's key (Settings
    → Music); in a scale of five or six notes the stack counts that scale's own notes, so every
    chord note stays in it. **Shape** puts a fixed chord on it whatever the key: Major, Minor,
    Dim, Aug, Sus2, Sus4, Maj7, 7, m7, Power or Octave; with neither a Scale nor a key, only the
    shapes are offered. **Inversion** takes the lowest notes an octave up (Root, 1st, 2nd, 3rd),
    **Open** spreads the chord by taking its second and fourth notes an octave up, and a note
    that would pass the top key comes down by octaves (a note met twice is kept once). Every
    chord note takes its root's start, length and velocity; where several selected notes start
    together the lowest is the root and the others are replaced; a chord note landing on another
    note of the channel replaces it. A root outside the key is left as it is, and the line under
    the window counts it; so is a chord that would land on a note hidden past the pattern's end
    ("1 chord left as it is: it would land on a note past the pattern's end"). While the window is open the roll shows the chords with the notes as
    they were faint behind them, and nothing changes until **Apply**: one undo step, "Chord".
    **Close** or Esc puts it away; opening another helper window (Quantize…, Arpeggiate…,
    Strum…) puts it away too, and the other way round, and so do closing the piano roll (F7) and
    File → New and Open. The window remembers its last applied choice until Dawsome closes. One
    Apply puts in at most 20,000 notes; past that it says how many it would and does nothing.
    No helper ever changes the pattern's length or touches a note kept past the end of a
    pattern made shorter unless you select it: with nothing selected they act only on the notes
    that start inside the pattern (checked again if the pattern is made shorter while the window
    is open), they put no note's start past the end, and where one of their notes would land on
    a hidden note you did not select, the hidden one stays and no note you had is lost:
    Arpeggiate leaves that step out, Strum and the scale steps leave that note where it was, and
    Chord leaves that root and its start as they are. A chord ends where its root ended.
  - **Arpeggiate…** (Notes menu) plays each chord of the selected notes (with none selected,
    of the channel's notes that start inside the pattern) as a run of notes. A chord is two or
    more notes starting together; a lone note and a step hit (a note of no length) are left as
    they are, and the line under the window counts them ("2 chords · 3 notes left as they
    are"). The run starts with the chord, steps at the **Rate** (1/4, 1/8, 1/8T, 1/16, 1/16T or
    1/32 note, whatever the snap), and ends where the chord's longest note ended: the last step
    is cut there. An arpeggio lasts only as long as its chord is held, so when a chord has fewer
    steps than notes the window says so on a line of its own ("1 chord too short for this
    rate"). A chord held past the pattern's end stops stepping at the end (its last step
    still sounds to the chord's end). **Pattern**: Up, Down, Up-down and Down-up (the top and
    bottom notes once each), Chord (the whole chord on every step) or Random (a new order each
    time through the chord's notes, and each chord its own; **Reroll** draws another, and the
    preview shows it before you apply). The seed fixes the result for the same notes; adding
    or selecting another chord earlier reshuffles the later ones.
    **Gate** is how much of each step a note sounds, 5 to 100 % (50 to start). **Octaves**, 1
    to 4, climbs the run that many octaves, leaving out notes above the top key (Chord ignores
    it). Each step plays with the velocity of the chord note it repeats. Each chord starts its
    pattern afresh; chords that overlap each play over their own length, and where two step
    notes would fall on one tick and key the longer, then the louder, stays. Swing, being applied
    as the pattern plays, swings the run too. Preview, Apply (one undo step, "Arpeggiate"),
    Close, the 20,000-note limit and the choice remembered are as in Chord.
  - **Strum…** (Notes menu) starts the notes of each chord (two or more notes starting
    together; lone notes and step hits are left and counted, as in Arpeggiate) one after
    another, as a hand strums. **Direction**: Low to high, High to low, or Alternate (low to
    high on the first chord, high to low on the next, and so on). **Delay** is how far apart the
    notes start, 1 to 48 ticks (4 to start), also shown in milliseconds at the song's tempo,
    rounded to the nearest. **Curve**, −100 to 100 (0 to start, **Reset** brings it back),
    bends the gaps: above 0 they shrink (the strum speeds up), below 0 they grow; the first and
    last notes stay the same distance apart whatever the curve. With **Keep ends** on (the
    start) every note still ends where it did, so a later note gets shorter (at least a tick
    long), and a short note holds back the notes strummed before it: none starts ahead of a note
    before it in the strum, and notes start together only where their ends leave no room; off,
    each note keeps its length and ends later. The first note stays where it was. No
    note is moved to or past the pattern's end: in a chord near the end the later notes bunch
    up on its last tick. On a swung pattern the strum starts where swing plays the chord, and no
    strummed note is left on a step swing would move (it goes a tick later, or a tick earlier at
    its end), so the strum keeps its order. Strummed again, notes that no longer start together
    are left alone. The line under the window counts the notes left where they were and those
    merged onto another (two moved onto one tick and key: the longer, then the louder, stays),
    each only when there are some ("2 notes left where they were · 1 merged onto another").
    Preview, Apply (one undo step, "Strum"), Close and the choice remembered are as in Chord.
  - **Up a scale step** and **Down a scale step** (Notes menu) move the selected notes (with
    none selected, the channel's notes that start inside the pattern) at once, one undo step
    each ("Scale step up", "Scale step down"). The scale is the roll's Scale when one is chosen,
    else the project's key; with neither, the rows are dim. A note in the scale goes to the
    scale's next note up or down (B to C in C major, crossing the octave); a note outside it
    moves as far as the scale note just below it does (C♯ in C major: up to D♯, as C goes to D;
    down to C, as C goes to B). Start, length and velocity stay. If any note would go past the
    lowest or highest key, nothing moves and the notice says so. Up then Down brings notes in
    the scale back where they were; a note outside it may not come back (A♯ in C major goes up
    to C, then down to B), and two notes can land on one key (A♯ and B both go up to C), when
    the longer, then the louder, stays. The notice then counts the notes merged so, and any left
    where they were ("Scale step up: 1 merged onto another").
  - The Quantize, Chord, Arpeggiate and Strum windows stand at the roll's right, under its
    strip, so the notes at the pattern's start stay in view while you choose; a roll too small to
    hold one there has it in the middle of its window. While one is open, its window takes no
    other clicks. Closing the roll puts the open one away unapplied. Each remembers its last
    applied choice until Dawsome closes, through File → New and Open (Quantize's too, since
    0.1.9).
  - **The grid** reads as the playlist's does (**Reading the grid**, under **Playlist**): a
    ruler of bar numbers over it, a double line and a brighter number every fourth bar, every
    other bar shaded a little lighter, and finer lines (beats, steps, half steps) that fade in
    as you zoom in; the ruler ticks each beat too, fading with the beat lines. Past the
    pattern's end the rows, their shading and the lines are all dimmed, so the empty bars read
    quieter than the pattern. **Snap: Line**, the snap the roll starts with, snaps to the
    finest lines drawn at least half strength: half steps from 24 px a step, steps from 12,
    beats below that. A click draws a note one snap unit long (the strip's **Len**, or the snap
    picker's hint where the strip has folded Len away), so the
    smallest note a click draws covers the smallest cell you see, and it follows the zoom;
    once you click or resize a note, its length is the one drawn next, at any zoom. Under
    **None** (single ticks) a click draws a Line's length.
  - **The key column** at the left is drawn as a keyboard: each black key covers two thirds of
    the column, the white key showing beside it, and every C is named. Pressing a key's row
    plays that key. The grid shows whole rows only, from the top: the few pixels left under the
    last whole row are plain ground over the scroll bar, where a press does nothing, and the
    keys scroll a whole row at a time, so no key is ever cut to a sliver.
  - **Zoom**: anywhere from 4 to 64 pixels a step (16 to start); Ctrl+wheel over the grid or
    the ruler zooms a quarter of a doubling a notch, keeping what is under the pointer in place.
    The zoom is kept for the next start. Scrolling along time (Shift+wheel, a page or a notch on
    the scroll bar, letting go of its thumb, Follow's jumps) comes to rest on a whole beat. The
    scroll bar under the grid runs the panel's whole width, under the keys too: at the
    pattern's start its thumb begins at the panel's left edge.
  - **The velocity lane** under the grid is 32 pixels tall, always, on a dark ground between
    two light lines: a stem's height is its note's velocity, 128 at the lane's top and 0 at its
    foot. Every note in view has its stem: one scrolled half out of view on the left has it at
    the lane's left edge, and the notes of a chord share one column, the taller stems showing
    above the shorter. Alt+drag across the lane draws a ramp: each note it crosses takes the
    ramp's value where its stem stands, the stem pinned at the left edge included.
  - **The strip** over the roll: the channel's name, then the snap picker (Line, Step, Beat,
    Bar or None, no word before it) and Len, Preview and Follow, the scale (its chooser half as
    wide as its longest name: a long name shows cut short with "…" there, and whole in its menu)
    and Fold, the **Notes** menu, and the roll's **Play** and **Loop**, the two a little apart
    from the rest; the velocity a lane drag
    sets and the "Rec notes" light come and go after them, and the pop-out grip stands at the
    right end. Where the roll is too narrow for all of it, the strip folds, step by step until it
    fits: Len goes (the snap picker's hint then says the length, "Snap: Line · draws 0:01:00"),
    then Preview and Follow become 24 px buttons with a small speaker and a small arrow (lit as
    their words were), then the scale's chooser narrows to 48 px (the arrow alone; its menu and
    hint name the scale), and last the channel's name is cut short with "…" to the room left,
    never to fewer than its first three letters ("Bass 808 low" becomes "Bas…"; its hint says
    the name whole). Play and Loop, the snap picker, the scale and Fold, Notes and the grip
    always stay. Beside the Library (a 700 px roll) Len folds, and with a scale chosen Preview
    and Follow fold too; the roll in its own window at its least width, 608, folds Len, Preview
    and Follow, with a scale the scale's chooser too, and with a long name the name, every
    control still showing (a name whose first three letters are wider than "Bas", the velocity
    readout or the "Rec notes" light can still push Loop past the edge: widen the window).
  - **Playing from the piano roll**: the strip's **Play** plays the notes the roll holds, this
    channel's notes of this pattern alone (not the other channels', not the faint notes), from
    the pattern's start, through the channel's real sound: its volume, pan, mixer insert,
    effects and routing, so it sounds as it does in the song, while the other channels on the
    same insert stay silent. **Loop** (on to start) repeats the pattern; off, it plays once and
    stops at the pattern's end. Edit notes while it loops and the next pass plays the edit;
    choose another channel or pattern and it plays that. It is the one transport, not a second
    player: the toolbar shows neither Pat nor Song lit and its position runs, Play in the
    toolbar takes back over (from the pattern's start, or from the song marker in song mode),
    the roll's Play while the song plays takes over from the pattern's start, and Stop (or
    Space) stops either. While a take records, the roll's Play is off: recording is the
    toolbar's, so stop the take first. **Shift+Space** is the roll's Play / Stop while the roll
    has the keys. Loop is kept for the next start.
- **Playlist**: tracks holding pattern clips, audio clips (trim, gain, waveform, time-stretch or
  resample with pitch shift) and automation clips (linear, hold, smooth and exponential segments);
  a pattern clip draws each note as a bar from its start to just before its end, as the
  piano roll does, by pitch over at least an octave where the lane has room (so a chord shows
  its intervals) and a row a key where not, a drum's step hit as a block a step wide, the rows a compact block in the clip's middle with a gap
  between them, softer notes paler, a note running past the clip's end cut there;
  pattern and song mode; a loop range; the timeline's scroll bar under the tracks, across the
  whole panel (under the track names too, so at the song's start its thumb begins at the
  panel's left edge). The lanes fit the panel, squeezing down to 32 px as tracks are added, then
  the tracks scroll; while they fit they grow up to 106 px, the "+ Track" row under the last track taking only its own height.
  Alt+wheel fixes a height (32, 48, 64, 85 or 106 px) and the header's Fit fits them again. A
  sound file
  dropped from the desktop on a track is a new audio channel and its clip there, from the bar,
  beat or step the Snap chose (several files on the tracks under it, one undo step). Clips of one
  pattern are linked (an edit changes them all) and say so with "×N"; while such a clip is
  selected, a chain right of the header's Fit unlinks every selected clip (each its own copy,
  "Pattern 1 (copy)", "(copy 2)"…) and, crossed once they play copies, links them back, one
  undo step a click; a clip's menu (Ctrl+right-click) does the same for that clip.
  - **Slip and split**: Ctrl+Shift+drag an audio clip's body (under its title strip) and the
    audio slides inside the clip while the clip keeps its place and length: drag right and
    earlier audio plays, the waveform following the hand as you drag. The drag moves by whole
    snap units as a move does (Alt: free) and stops at the sound's first and last frame; one
    undo step. **Split** (Ctrl+E, or the Edit menu) cuts every selected clip that the song
    marker crosses in two at the marker; with nothing selected it cuts the clip under the
    pointer where the pointer is, on the nearest snap line (Alt: free). The right part goes on
    playing what the clip played after the cut, and the right parts are selected afterwards;
    all the cuts of one Split are one undo step, named Split in the Edit menu. A cut inside a
    fade ends the fade at the cut: the left part keeps it, the right part plays at full level.
    A song holds 4096 audio clips at most, and a Split that would pass that is refused with the
    reason. Pattern clips do not slip; a split
    pattern clip stays linked to its pattern. A note the cut runs through ends at the cut, as
    at any clip's end: a channel that plays its sample whole still plays it whole.
    **Chop at the snap** (Ctrl+Shift+E, or the Edit menu) cuts every selected audio clip at each
    line of the playlist's snap that falls inside it: every bar, beat or step (a step when the
    snap is None), following the song's time signature changes. The pieces stay where they were
    and play exactly as the whole clip did (a stretched or warped clip's pieces keep its stretch
    and its warp markers) while at most two clips sound together at a cut; where three or more
    overlap there, the sum of what plays can differ in its last bits (about a ten-millionth of
    full scale, far below hearing), because it is added up in another order. The fade in stays
    on the first piece and the fade out on the last. A
    line inside a fade in or a fade out is left uncut (a piece's fade cannot carry on into the
    next), and the toolbar says how many were; a line exactly at a fade's end is cut. The new
    pieces are added to the selection, every clip selected before staying selected, and the
    whole chop is one undo step, named Chop. A clip with no line inside it is left as it is,
    and when no clip is cut the toolbar says why. A line closer than 2 ms to the cut before it,
    or to an edge of the clip that cuts into its sound, is left uncut too and counted apart (a
    piece shorter than the 2 ms declick would ramp away to nothing once moved, and a short first
    or last piece would make the seam ramp, so the pieces would no longer play as the whole
    clip); a tick is that short only above 312.5 BPM (at the usual 96 ticks a beat).
    **Split at markers** (the Edit menu, or an audio clip's menu) cuts every selected audio clip
    at the slice markers of its sound (set in the sample editor) that fall inside the part the
    clip plays; markers outside it are passed over. A stretched or warped clip is cut where each
    marker plays through its stretch and warp markers. Each cut lands on the last tick at or
    before the marker's moment, so a piece starts at its marker or less than a tick before it
    (5.2 ms at 120 BPM) and its hit's attack stays whole; a marker in a clip's first tick makes
    no cut, and two markers in one tick cut once (the toolbar counts those as falling on a line
    already cut). As with Chop, the pieces left in place play exactly as the whole clip did
    (with the same last-bits exception where three or more clips overlap), a
    marker inside a fade or closer than 2 ms to another cut or to a cutting edge is left uncut
    and counted (the toolbar says how many of each), the pieces are added to the selection, and
    the whole split is one undo step, named Split at markers, with the same 256-piece and
    4096-clip limits. When nothing is cut the toolbar says why: no slice markers on the clips'
    sounds, none inside the clips, or every one left uncut.
    One chop makes at most 256 pieces of a clip (a long clip by step can pass that: chop it by
    beat or bar, or select less), and a chop past that, or past the song's 4096 audio clips, is
    refused with the reason, nothing changed. Pattern clips are not chopped.
  - **Fades and crossfades**: point at an audio clip at least 24 px wide, or select it, and a
    round handle in the accent colour shows at each top corner of its body; a clip you are not
    pointing at shows none. Drag the left one inward for a fade in, the right one for a fade
    out (on the snap, Alt: free; each stops at the other); the handle grows and the pointer
    turns to a sideways arrow as you point at it, and the hint bar says the fade's length while
    you drag. The handle then sits where the fade ends; the fade shows as a line from the
    clip's foot to its top, the part of the clip above the line shaded and the waveform
    following it; a double click on a handle takes its fade off; one undo step each. Fades are linear and counted in frames, so they keep their
    length when the tempo changes. A split keeps the fade in on the left part and the fade out
    on the right. **Crossfade** (Ctrl+Shift+X, or the Edit menu) on two selected audio clips
    that overlap on one track fades the earlier out and the later in across the overlap, one
    undo step. Where a clip's edge cuts into its sound (it starts past the sound's start or
    stops before its end), a 2 ms ramp plays there so the cut does not click, unless the
    clip's own fade there is longer, or the clip next to it goes on with the same sound (a
    split's two parts play as the clip did whole, a cut exactly at a fade's end too). A cut
    inside a fade ends the fade at the cut: the left part fades up to the cut and the right part
    plays at full level from there, each with a 2 ms ramp at the cut. A cut that leaves a sliver
    shorter than 2 ms ramps at the cut too, so it no longer plays exactly as the whole clip. A
    project with a fade is saved as format
    version 12, which earlier versions of Dawsome refuse to open.
  - **Transient marks**: a selected audio clip shows a small tick along the top of its body
    at each hit Dawsome found in its sound, drawn where that hit plays. The finder looks for a
    sudden rise in loudness, so it is good at clear hits (drums, plucks, short notes) and poor
    at soft or legato material (pads, bowed or sung lines), which gets few marks or marks in
    the wrong places. Markers can always be placed by hand. For a long sound the marks appear
    a moment after the waveform.
  - **Tempo of a loop**: an audio clip's settings strip (double-click the clip to show it)
    starts with the tempo Dawsome reads from its transient marks, for the part of the sound
    the clip plays: "128.0 BPM · 2 bars" when it is sure and the clip is cut to a whole number
    of beats (the bars are left out when the clip's length and its beats disagree by more than
    a third of a percent: the beats' tempo is then shown), "About 128.0 BPM? Check it with the
    metronome." when it is not sure (as when every beat holds two more hits evenly between, so
    the beat might as well be three times as fast), "No clear
    beat. If this is a 4-bar loop: 120.0 BPM." for a short sound with no clear beat (a guess
    from its length alone), "No steady beat found." when there is nothing to go on, and "The
    tempo changes along this sound; no one tempo fits." for a drifting recording. A reading
    can be half or double the tempo you hear; between the two, Dawsome shows the one nearer
    the song's tempo (double only when most beats hold a hit halfway to the next). **÷2** and **×2** halve or double it, and the field beside them takes a
    tempo you type (Enter sets it); this correction lasts for the session only and is not saved
    with the project. **Fit to song** stretches the clip (through the same rule as an Alt drag
    of its right edge, keeping its Stretch or Resample choice, Stretch when it has none) so the
    beats of its part fill as many of the song's; after it the strip says what tempo the clip
    plays at. A fit is counted in frames, so it does not follow a later change of the song's
    tempo: the "plays at" figure then shows it is off. **Use as song tempo** sets the song to
    the tempo the clip plays at and trims the clip to hold the same part of its sound at it;
    other clips stay as they are, as when you type a tempo. Each of the two is one undo step,
    and both are dim while there is no tempo (type one first). A stretch past a quarter or four
    times, or a song tempo outside 10 to 522 BPM, is refused with the reason. The reading
    needs clear hits: pads, sung lines and very busy mixes get unsure or no readings, and a
    triplet or 6/8 feel can read at 3:2 of what you hear (type the tempo then).
  - **Warp markers**: one clip can stretch by different amounts in different parts. Select an
    audio clip and press **Warp** in its settings strip (double-click the clip to show it) or
    Ctrl+Shift+W; Esc, Warp again, or selecting something else leaves warp mode. In warp mode
    the clip's body takes only marker presses: a double click adds a marker on the nearest
    transient mark within 8 px, else where you clicked, and pins that moment where it plays now,
    so adding a marker never moves the audio. Drag a marker's triangle at the top to move that
    moment of the audio in time (on the snap, Alt: free); the markers either side stay put and
    the parts between them stretch, the waveform redrawn as you drag. A marker stops 64 frames
    from its neighbours and the sound's ends, and where a part would stretch past a quarter or
    four times its length. A double click on a triangle removes the marker. Each add, move or
    removal is one undo step. The first marker on a clip that is not stretched turns stretching
    on (Stretch, its pitch kept, at its own length), so the clip is silent for a moment while
    that first stretch is made; after a move the clip plays its previous stretch until the new
    one is ready, and its title says "stretching…" meanwhile. The title strip still moves the
    clip and its edges still trim and stretch it. A clip holds 256 markers at most. A new
    stretch length that would push a part between markers past a quarter or four times is
    refused with a notice: remove the warp markers first. An edit of the sound that changes its
    length (crop, delete) is refused while any of its clips has markers, for the same reason.
    A project with warp markers is saved as format version 13, which earlier versions refuse.
  - **Quantize audio** (Ctrl+Shift+Q, or the Edit menu): on each selected audio clip, every
    transient mark inside the part the clip plays is moved to the nearest line of the snap (a
    step when Snap is None) with a warp marker, so the hits land on the grid and the audio
    between them stretches to fit. A hit whose line an earlier hit took, or whose move would
    break the markers' spacing or stretch limits, stays where it is. All the selected clips
    change in one undo step, and the toolbar says how many hits moved ("6 of 7 hits moved to
    the grid"), or that nothing is selected or no hits were found.
  - **Reading the grid**: a bar is the time signature's beats (four quarters in 4/4, three in
    3/4, six eighths in 6/8), and a new pattern is one bar long, so its clip fills one bar. The lanes' lines mark the bars and, between them, the beats; every fourth bar
    (1, 5, 9, …) starts with a brighter double line and has its number written brighter in the
    ruler, so a song reads in phrases of four bars. Every other bar is shaded a little lighter
    (every other four bars when zoomed far out), so the bars read as blocks even where their
    lines are faint. Beat lines fade in as you zoom in and are gone when the beats are only a few
    pixels apart. Inside a loop range the lanes keep the loop's tint, unshaded.
  - **Zoom**: anywhere from 16 to 256 pixels a bar (64 to start). **−** and **+** halve and
    double it; Ctrl+wheel over the lanes or the ruler zooms a quarter of a doubling a notch,
    keeping what is under the pointer in place. The zoom is kept for the next start. Scrolling
    along time (Shift+wheel, a page or a notch on the scroll bar, letting go of its thumb, − and
    +, Follow's jumps) comes to rest on a whole beat, or on a whole bar while beat lines are not
    drawn, so the view never starts on a sliver of one; a drag of the thumb is smooth while you
    hold it.
- **Sample editor**: a sampler's or an audio channel's sound in a window of its own (a
  double-click on an audio clip, or Edit sample… in the channel's right-click menu or at the
  foot of its instrument window): its waveform a lane a side, zoomed with Ctrl+wheel from the
  whole sound to the single frames; a selection dragged across it, its edges snapped to the zero
  crossings (Snap to zero, on until switched off), played on its own; Crop, Delete, Silence, Fade
  in, Fade out, Gain, Normalize and Reverse, over the selection or the whole sound, each one undo
  step, and Revert. The file is never changed: the project keeps the edits and every clip of the
  channel plays the file through them (a crop or a delete moves the clips after it so each plays
  what it played); Save as new file… writes the sound as it plays to a 32-bit float WAV beside
  the project's takes. Opened from a clip, the clip's part of the sound is marked on the ruler;
  a file changed on disk since its edits (another length) is said in the heading.
  **Slice markers** mark where slices of the sound begin, for Split at markers on the playlist:
  each a dashed line in the accent with a round handle at the top of the waveform. M adds one at
  the cursor (where Play is while it plays, else the selection's start, else where you last
  clicked), a double-click on an empty spot of the strip under the ruler where the handles sit
  adds one there (a double-click on the waveform below it still selects the whole sound);
  drag a handle to move its marker, right-click or double-click the handle to remove it, and
  **Clear all** on the Slices row, under the Edit row, removes them all; the foot line counts them at its right.
  Each is one undo step. While Snap to zero is lit a marker lands on the nearest point within
  2 ms where the wave rises through zero (Alt, or Alt+M: where you put it). A sound holds 256
  slice markers at most, none on its first frame or at its end; a marker refused says why on
  that row. A crop, a delete or a reverse carries the markers with the sound, and Revert takes
  them back to where the file has them. Markers are marks only: they change nothing that plays
  and earlier versions of Dawsome read past them.
  **Find hits** on the same row places slice markers where the sound's hits begin, in one undo
  step, beside the ones you placed (a found hit within 2 ms of one of yours is left to yours,
  and one within 2 ms of the sound's start or end is left out: it would make a piece too short
  to play). Each found marker lands on the nearest point within 2 ms where the wave rises
  through zero.
  Found markers are drawn dimmer, with a hollow handle; drag one and it becomes one of your own
  (one step); right-click or double-click removes it, as with yours. Once hits were found a
  **Sensitivity** slider (0 to 100, 50 at first: the hits the transient marks show) sits beside
  Find hits: drag it right to find softer hits, left
  for only the clearest; the found markers follow as you drag, your own stay, and letting go is
  one undo step (Esc while dragging lets the drag go unkept). The Up and Down arrow keys, or
  Ctrl and the mouse wheel, over the slider move it one at a time, each move one undo step. **Clear found** removes the found markers and keeps yours; Clear all
  removes both. The foot line counts both ("12 slice markers · 9 found"); when none are found
  the Slices row says so and what to try, and past 256 slice markers in all Find hits keeps the
  strongest hits and the row says how many it found. The finder is the transient marks' own: good at clear hits (drums,
  plucks, short notes), poor at soft or legato material (pads, bowed or sung lines), where you
  place markers by hand. While the editor first reads a long sound, Find hits says so and waits.
  `dawsome onsets <sound> [--sensitivity N] [--slice-markers] [--json]` prints the same hits or
  slice markers for scripts.
  **Slice to keys** on the same row makes the sound's slices playable from keys, in one undo
  step: a new sampler named "<channel> slices" of the same file, with the sound's edits and both
  kinds of slice marker, the source's volume and pan, slice 1 (the part before the first marker)
  on C5 and each next slice one key up, each at the speed it was recorded; and a new pattern of
  the same name with one note per slice in order, so playing the pattern plays the sound back.
  Each note starts on the tick at or before its slice's start at the project's tempo (the sound
  at its own speed: a clip's stretch or warp markers are not followed) and lasts to the next
  note, the last one the length of its slice (at least a step). Opened from an audio clip, the
  pattern's clip goes where that clip starts, on the first track below it with room (a track
  is added when there is none). The new channel and pattern are selected, so the computer
  keyboard, a MIDI keyboard and pattern mode play them; the source channel is left as it was.
  It takes up to 64 slices (C5 to D#10); a sound with no slice marker or with more slices
  dims the button, and the hint bar says why. On such a sampler a new slice cuts the one
  before it (Cut itself, turned on), each slice stops at the next marker, and the last 2 ms of
  each slice fade out (all of a shorter slice), so nothing clicks. **Play to end**, on the same
  row while the editor shows such a sampler, lets each key play on to the sound's end with
  several slices sounding at once (Cut itself off); off again, each slice stops at its marker
  and cuts the one before: turning Play to end off turns "One note at a time" (Cut itself)
  back on. **Slices on keys**, on that row too, is lit while the keys play slices (and shows,
  unlit, on any sampler with slice markers): off, in one undo step, every key plays the whole
  sound again at a speed from the key, the markers kept and Cut itself left as you set it;
  lit again, the keys play the slices, each to the next marker. Play to end shows only while
  it is lit. A slice follows a note's velocity as the sampler itself does (the level is the
  velocity, weighted by the instrument window's Velocity), not by an instrument set's curve.
  Moving, adding or removing a slice marker moves the slices the keys play. Reverse and a
  start point are not taken while the keys play slices: the instrument window dims Reverse
  and Start, the hint bar says why, and Slices on keys is dimmed while either is set. Giving
  such a sampler another file (Change sample…, a drop on its row, a Library sound let go of on
  its header) takes its slice markers away with the old file and turns Slices on keys off in
  the same undo step. A project with
  such a sampler is saved as format version 14, which earlier versions of Dawsome refuse by
  that number.
- **Mixer**: the master and 16 inserts (up to 500), faders, pan, mute, solo, sends (a send that
  would make a loop is refused), up to ten effects per insert. Mixer insert… in a channel's
  right-click menu (and at the end of its instrument window's Out list) gives the channel an
  insert of its own, the first free one, and opens the mixer there. Built in: a three-band EQ, a delay
  (in milliseconds or synced to the tempo), a reverb, a limiter, the Pressure4 compressor and
  Density saturator ported from Airwindows, a filter, a distortion, a chorus, a flanger, a
  phaser, a gate and a stereo width.
  Plugin effects (CLAP or VST3) go in the same chain.
  - **The header's routing control** (− "Insert 3 → Master" +), centred in the mixer's header,
    names the selected insert and where it goes; the effects area has no title of its own.
  - **The effects area**: right of the strips, the selected insert's effects, in the room the
    strips leave (at least 332 px: in a narrower window the strips scroll under it). Each effect
    is a block, in chain order (the order the sound goes through them), left to right, a line
    under the one before when the room runs out; the wheel scrolls the lines when they are
    taller than the area. A block's head holds a green light like a strip's, the effect's name,
    ‹ and › and a remove ×; under it its settings as knobs, the value under each (drag right
    for more, Shift for fine, double-click for the default, right-click to automate or link a
    controller), five to a row and two rows at most. A choice (the Filter's type, the Phaser's
    stages) is a button: each click picks the next. A plugin effect shows its first ten
    settings; its menu's Parameters… has them all, and a double-click on its name opens its
    window.
  - **The light** switches an effect on or off, one undo step ("Effect on", "Effect off"): an
    effect that is off is passed by, the insert's sound going on unchanged, with its settings
    kept; switched on again it starts clear (a delay's old echoes are gone). **A new effect
    starts off**: "+ Add effect", the tile after the last block, puts the effect chosen at the
    end of the chain with its light off, so click the light to hear it. A project saved before
    effects had a light plays every effect on (the file writes `"on":false` only for one that
    is off).
  - **The order**: drag a block by its name past the middle of the block beside it to swap
    them (Esc while dragging puts it back), or click its ‹ or › to move it one place; each move
    is one undo step. Right-click a block for Remove (and a plugin's Parameters…), or click its
    ×.
  A new project starts with the Limiter as the master's first effect, on (ceiling −0.3 dBFS,
  release 100 ms, gain 0 dB), so chords and sounds played together never clip the output or an
  export; a project saved before keeps its master as it was (add the Limiter from the add tile).
  The Limiter's Gain (0 to +24 dB) raises the sound before it is limited: turn it up to make a
  mix louder and denser while no sample passes the ceiling. At 0 dB it changes nothing, so a
  project saved before Gain existed sounds as it did.
  - **Filter**: low-pass, high-pass, band-pass or notch (a state-variable filter), with a Slope
    of 12 dB per octave (one stage) or 24 dB (two in series, steeper: the classic synth filter
    sweep). Cutoff sweeps 20 Hz to 20 kHz evenly in octaves (632 Hz at the middle), and stops at
    45% of the sample rate (19.8 kHz at 44.1 kHz); Resonance sets Q from 0.5 to 20, also in
    octaves (the default 10% is Q 0.72, close to a flat Butterworth response). Both slopes ring
    the same amount at the cutoff. Above the default, the low- and high-pass turn themselves
    down as Resonance rises (by √(0.72/Q): nothing at the default or below, 14.4 dB at 100%), so
    a resonant sweep stays near the level of the sound it sweeps instead of jumping 13 dB over
    it; a sine right at the cutoff still comes out 11.6 dB louder at 100%. The band-pass stays at 0 dB at its cutoff and only
    narrows, and the notch never rises, so neither is turned down. No mix: the dry sound is what
    the type takes out.
  - **Distortion**: Drive (0 to 40 dB) into a soft clipper (tanh, which itself never goes past
    full scale), its aliasing lowered by its antiderivative (first-order ADAA, about as much as
    2× oversampling) with no added latency; then Auto gain, Tone, a gentle one-pole low-pass
    from 1 kHz to 20 kHz, Output (−24 to +6 dB) and Mix. Auto gain (on by default) turns the
    distorted sound down by about as much as the drive made it louder (d/(1 + d/40) dB for d dB
    of drive: 9.2 dB at the default 12, 20 dB at 40), so you hear the change in tone, not just
    a jump in level; how much louder a sound gets depends on the sound, so it keeps the level
    roughly (within a few dB), not exactly. Switch it off to drive the next effect harder. The
    anti-aliasing delays the distorted sound by half a sample, so at a partial mix the top of
    the band dips a little (−2.4 dB at 10 kHz, 44.1 kHz, mix 50%). Silence stays exactly silent.
  - **Chorus**: three voices of the sound, each 15 ms late, their delays swept by one slow sine
    (Rate, 0.1 to 5 Hz, 0.5 Hz by default) at 0°, 120° and 240° of it; Depth 100% sweeps each
    5 ms either way (10 to 20 ms; the default 30% sweeps 1.5 ms, a gentle wobble of about 8
    cents, as the classic Juno chorus). The right side's sweep runs 90° ahead of the left's, so
    even a mono sound comes out wide. The three are added at the level of one (their sum over
    √3) and cut below 150 Hz, so a bass or a kick keeps a clean low end, then mixed with the dry
    sound at equal power (Mix: at 50% each at −3 dB, so the chorus keeps the sound's level);
    no feedback. Below 150 Hz the sound is the dry part alone, so at 50% the deep bass is 3 dB
    lower. Between whole samples the delayed sound is read by the same 4-point Hermite
    interpolation as a pitched sample, which dulls the highs less than a straight line between
    samples would.
  - **Flanger**: the sound mixed with a copy of itself a few milliseconds late: Delay (0.1 to
    10 ms) is the longest the sweep reaches, and Depth how far below it the sweep goes, as a
    share of it (at 100% down to 2 samples, the shortest it reads, so the sweep stops just
    short of no delay at all). Rate 0.05 to 5 Hz; Feedback (−95% to +95%) sends part of the
    delayed copy back in, sharpening the comb (negative feedback moves its teeth by half a
    step). Spread (0° to 180°, 90° by default) runs the right side's sweep that far ahead of the
    left's, so the flange moves across the stereo field; at 0° both sides share one sweep (mono).
    Mix is equal-power (at 50% the dry and the delayed sound each at −3 dB), and 50% gives the
    deepest notches.
  - **Phaser**: the sound through a chain of 4, 6 or 8 allpass stages (Stages), each turning
    the phase by 90° at one frequency that a slow sine sweeps, mixed with the dry sound so the
    notches where the two meet out of phase move up and down (two notches for 4 stages, three
    for 6, four for 8). Center sets the middle of the sweep, 100 Hz to 4 kHz evenly in octaves
    (632 Hz at the middle), Depth its span (0 to 4 octaves, half either side), Rate 0.05 to
    5 Hz; the sweep stays between 20 Hz and 45% of the sample rate. Feedback (−95% to +95%) runs
    the chain's output back into it, for resonant peaks between the notches. Spread (0° to 180°,
    90° by default) runs the right side's sweep that far ahead of the left's, so the notches
    swirl across the stereo field; at 0° both sides share one sweep and the effect stays
    mono-compatible. Mix is equal-power (at 50% the dry and the phased sound each at −3 dB), and
    50% gives the deepest notches.
  - **Gate**: Threshold (−80 to 0 dBFS, −40 by default), Attack, Hold, Release, and Range (how
    far a closed gate turns the sound down, −80 to 0 dB; at 0 dB it leaves the sound
    untouched). Fixed: the level it listens to is the louder side's RMS over about 10 ms, as a
    meter reads it (so hiss at −50 dBFS reads −50, though its peaks reach about −40); it opens
    at the threshold and stays open down to 3 dB under it (hysteresis, so a level hovering at
    the threshold does not chatter), then for the hold, then closes by the release. Attack and
    release are the times the gain takes to cover 63% (1 − 1/e) of its way. No sidechain
    input.
  - **Stereo width**: 0% is mono (both sides the middle of the two), 100% leaves the sound as it
    is, bit for bit, and 200% doubles the difference between the sides. Width only changes what
    differs between the sides: a mono sound (a single sample, a mono instrument) passes as it
    is. Bass mono (Off, or 50 to 500 Hz) makes the sound mono below that frequency: the
    difference between the sides goes through a 12 dB per octave high-pass there, so an octave
    below it the sides are about 12 dB quieter, and the middle is untouched.
- **Meters**: a window of its own (the digit 7, or Edit → Meters…, opens and closes it) that
  measures the master as you hear it, after its effects, fader and pan, but never the metronome
  (ITU-R BS.1770-5 and EBU Tech 3341, as `render --report` measures a file). It measures
  whether or not it is open, from the moment the app starts, so you can open it after playing.
  - **Momentary** is how loud the last 0.4 s were and **Short-term** the last 3 s, in LUFS.
  - **Integrated** is how loud the whole song played since the last Reset is, in LUFS: the
    number streaming services and broadcasters turn songs to. It reads in the meters' green
    when it lies within 1 LU of the target.
  - **Range** is how far the song's loud and quiet parts lie apart, in LU (it settles after
    about a minute of song).
  - **True peak max** is the highest point the wave reached between the samples, in dBTP, and
    **Peak max** the highest sample, in dBFS, both since the last Reset. The Limiter holds the
    samples under its ceiling; between them the wave can go a little higher, which is what True
    peak shows.
  - The two **peak meters** show each side's samples from −60 to 0 dBFS: they rise at once,
    fall 20 dB a second and keep a mark at the highest point for 1.5 s; the small mark over a
    meter turns red when that side passed 0 dBFS, until Reset.
  - The **loudness bar** runs from −40 to 0 LUFS: it fills to the momentary loudness, a line
    marks the integrated loudness, and ticks mark broadcast's −23 ("EBU") and streaming's −14,
    the target's brighter.
  - **Target** (−14, −16 or −23 LUFS) chooses what the integrated loudness is held to; it is
    kept for the next start. **Reset** forgets the integrated loudness, the range and both
    maxes and turns the red marks off; Play does not, so a song played in parts still reads as
    a whole, and opening or starting a document resets them.
  - A note played while the song is stopped moves the peak meters and the momentary
    loudness, and counts in the maxes, but stays out of the integrated loudness and the range,
    which only the song played adds to.
  - A line at the window's foot says when a plugin sent samples that are not numbers; they
    are measured as silence. "—" stands for no reading: silence, or a song shorter than the
    0.4 s (3 s for Short-term and Range) a reading needs.
  - The **spectrum** at the window's top shows how loud each frequency is, from 20 Hz at the
    left to 20 kHz at the right (lines at 50, 100, 200 and 500 Hz and 1, 2, 5 and 10 kHz), and
    from 0 dB at the top to −90 dB at the foot (lines every 20 dB). A full-scale sine wave reads
    0 dB. The bright curve is the sound now: it rises at once and falls back over about a third
    of a second. The grey line over it holds each frequency's highest point for 1.5 s, then
    falls 20 dB a second. It shows while the window is open, the song playing or not, so a
    note played while stopped shows too.
  - **Tilt** turns the curves 4.5 dB per octave about 1 kHz (lower frequencies down, higher
    ones up), so a mix that sounds balanced reads about flat; it is off at first and kept for
    the next start.
  - The spectrum reads the two sides added together, so a sound that is opposite on the left
    and right (one side the other turned upside down) cancels and shows nothing.
  - It reads the newest 4096 samples at a time, so its frequencies lie about 11.7 Hz apart at
    48 kHz: in the bass, where that is wide on the scale, the curve draws as steps. Above half
    the song's sample rate there is nothing to show, so at a rate under 40 kHz the curve ends
    before 20 kHz. The level lines' words sit on the plot's own ground, so the curves pass under
    them.
  - **The export's report**: a WAV or MP3 export (the pattern or the song) is measured the same
    way as it renders, and ends on a report of the file: its name, the integrated loudness
    (LUFS) with the window's target beside it (green within 1 LU, as in the window), the
    loudness range (LU), the true peak (dBTP) and the sample peak (dBFS), one decimal each and
    "—" where there is no reading, a line when a plugin sent samples that are not numbers, and
    the plugins that failed. The numbers are `dawsome render --report`'s for the same project
    and bars. It reads the master's frames before the file rounds them, so measuring changes no
    byte of the file; an MP3's are of the frames the encoder was given, not of the decoded file
    (the report says "Measured before MP3 encoding"), which can peak a little higher. OK, Enter
    or Esc closes it; nothing is written beside the file. Stems are not measured.
- **Sound**: a sample or an instrument set's sound played off its own pitch (another key, the
  channel's tuning, the bend, the mod wheel's vibrato, a resampled audio clip) is read between
  its recorded frames by 4-point cubic Hermite interpolation, a common realtime choice in
  samplers: less of its highs is dulled or folded back below than with a straight line between
  frames. At its own pitch it plays its frames exactly as recorded.
- **Library**: one panel down the left with one search over its sections: Instruments (the
  starter kit's drums, the instrument sets, your own SFZ sets and your plugin instruments by
  maker, a VST3 one marked so), Samples (your sample folders and the shipped one-shots and
  loops, with preview) and MIDI devices (what is plugged in). A click plays the sound at the
  level a new channel plays it (a step of it on a channel just added). Drag a sound or an
  instrument onto the rack or a playlist track, and a MIDI keyboard onto a rack channel to play
  that channel whatever is selected. A click on a group's label (the kit, the instrument sets
  and each kind, your own sets, the plugins and each maker, Audio input) folds it or opens it;
  on a first start every group shows folded, its label alone, and later starts keep the groups
  as you left them.
- **Instrument sets**: multisampled instruments read from SFZ files (key and velocity zones,
  loops, release, round robin), played from the piano roll, a MIDI keyboard or the computer
  keyboard like any instrument.
- **Sound settings**: a sampler's or a set's instrument window (a double-click on its name in the rack)
  sets how its notes end (One-shot or Hold), its tuning and bend range, attack and release, a
  low-pass filter, how much velocity counts and, for a sample, its direction and start. **One
  note at a time**, in the channel's right-click menu in the rack (ticked while on): a new note
  ends the one before it on that channel, like plucking a bass string, falling over the release
  (over 2 ms without one), so a fast line does not stack; the 808 basses are added with it on,
  every other sound with it off, and a channel's hint in the rack says when it is on.
- **Dawsome Synth**: a synthesizer of Dawsome's own, a channel like any instrument: two
  oscillators with unison and noise, a resonant low-pass with its envelope, an amp envelope, an
  LFO, glide and velocity, 16 voices, its knobs in its instrument window and eight presets to
  start from (see [Dawsome Synth](#dawsome-synth)).
- **External input**: a channel that plays an audio input live (a synth or keyboard cabled into
  your interface): pick its device and channels in its window and it plays through its volume,
  pan and mixer insert like any channel, playing or stopped (Library → Instruments → External
  input).
- **Recording**: one Record button and a switch beside it saying what a take records, Notes or
  Audio, after a one-bar count-in, a click on each of the bar's beats (a key struck there and
  held into bar 1 starts on bar 1). Notes
  go into the piano roll the moment each ends, which scrolls up or down to show each key struck
  on the channel it shows: in pattern mode over the pattern as it loops, each
  pass adding (delete first to replace; a take with notes selected gets a new pattern, a blank
  take becomes a pattern); in song mode into the blank take selected, else a new take of the
  channel's, "Kick take 1", which starts one bar long at the song marker (Record plays from
  there) and grows by whole bars as you play; no clip is placed, so put the take on a track
  yourself. Patterns and takes: the pattern box's right arrow, past the last, makes a pattern in
  pattern mode and a take in song mode; switching modes turns a blank pattern into a blank take
  and back, and leaves one with notes as it is. While a take of notes runs, a click in the
  Library previews nothing until Stop.
  Audio records what you hear (the master) or the line in (the selected input channel's device,
  else the default input) into "<project> take N.wav": one pass of the pattern in pattern mode,
  until Stop in song mode, a clip from the song marker; the takes' channels fold under one
  Recordings row in the rack and their files are in the Library under Recordings. Capture
  (Ctrl+Shift+R) turns the notes you played in the last 30 s, without recording, into notes.
  Every take is one undo step (Undo keeps an audio take's file).
- **MIDI**: input ports (the ALSA sequencer on Linux, WinMM on Windows), controller links with
  learn, and the computer keyboard as a piano (Tab is its sustain pedal). Until you choose,
  every input port plays and shows ticked under MIDI input in Settings (F10) and in the
  Library's MIDI devices; the first tick you change is your choice, and from then on only the
  ticked ports play. On Windows a device moved to another USB socket may come back as
  "2- Name"; a port ticked as "Name" plays it while no port of that name itself is found. A keyboard's sustain
  pedal holds the notes you let go of until it lifts (a take records them as they sounded); its
  pitch bend wheel bends the notes you play, ±2 semitones unless the instrument window's Bend
  says more (up to ±24); its mod wheel opens a channel's low-pass filter when it is on, else adds
  a vibrato. A controller link on the mod wheel (CC 1) or the pedal (CC 64) takes it instead. A
  channel with a MIDI out sends the pedal, the bend and the wheel on to its instrument; a CLAP
  plugin gets them too (the bend and the wheel as MIDI, when it takes MIDI), and a VST3 plugin
  as the parameters its MIDI mapping names for them (none, when it maps them to nothing).
- **Files**: projects saved as `.dawsome` files (JSON inside; `.json` projects open too) with
  autosave and recovery after a crash, recent files, MIDI file import and export per pattern,
  export to WAV (16-bit, 24-bit or 32-bit float) or MP3
  (320 kbps), a 16-bit file dithered (TPDF noise of one step at most, so a quiet fade ends in a
  soft hiss rather than in steps; the export dialog's Dither set Off rounds plainly), each ending
  on a report of the file's loudness and peaks (see **Meters**), and export for other programs: the song as one MIDI file, stems, DAWproject (see
  [Taking a song to another program](#taking-a-song-to-another-program)). A project opens on its
  music: the first clip on Track 1 (else on the topmost track holding one) chooses the pattern and
  channel shown, in song mode.
- **Plugins**: CLAP and VST® 3 instruments and effects, scanned in separate processes so a
  crashing plugin never takes the app down, listed in one list with their format (a plugin
  installed in both formats is one row, its CLAP build); a plugin's own window (CLAP or VST3), or
  a parameter window for one without, and for any plugin from its channel's right-click menu
  (Parameters…) or its mixer block's: its settings as a list of sliders in a window of its own,
  grouped as the plugin groups them, each one automatable by a right-click (a VST3 plugin's
  stepped parameters snap to their steps; the ones its MIDI mapping names are left out); a plugin
  that restarts is made again from its state; plugin state is saved in the project (a VST3
  plugin's as `.vstpreset` data), and kept when the plugin is missing. A VST3 plugin that delays
  its sound says so in its parameter window and its hint (CLAP plugins report no delay here).
- **Plugin presets** (CLAP and VST3): the parameter window's Presets page (its heading's switch, or
  Presets… in a plugin channel's menu or a plugin effect's mixer menu) lists the plugin's own
  presets by category, found by a child process (a plugin that crashes or hangs leaves those
  listed before it; the footer says why the list stopped) and kept per plugin file; a filter box
  (name, category, maker, tag; Esc clears it); a click loads a preset, Up and Down the next and
  the one before, each load one undo step ("Plugin settings"), the last loaded marked until an
  undo takes it back; Rescan makes the list again. A refused load changes nothing and says why;
  a plugin that loads presets only while audio plays is said not to have loaded yet while the
  app is stopped and silent, and its preset lands when audio next runs. While a filter is typed
  the footer counts what it keeps ("12 of 637 presets").
- **VST3 preset files**: a VST3 plugin's Presets page lists the `.vstpreset` files in the
  standard folders, each holding `<maker>/<plugin name>/` (characters `\*?/:<>|` in either name
  become `_`): on Linux `~/.vst3/presets`, `/usr/share/vst3/presets`,
  `/usr/local/share/vst3/presets` and `vst3/presets` beside the program; on Windows
  `Documents\VST3 Presets`, `%APPDATA%\VST3 Presets`, `%PROGRAMDATA%\VST3 Presets` and
  `VST3 Presets` beside the program (the folders the VST3 SDK names). A file is listed when its
  header names the plugin; subfolders are its categories (files at the top come first, under no
  heading), its name the file's. No plugin code runs to list them, and the list is made afresh
  each time the page opens. A load reads the whole file and checks it: a file cut short, broken
  inside or made for another plugin changes nothing and says why. It is one undo step, the
  project then holding the file's states. With none, the page says where to put them (the first
  folder). `dawsome-app --vst3-preset-path <dir>` (repeatable) lists from those folders
  instead.
- **Undo**: every edit, 500 steps back.

## Swing

Swing plays every second 16th note of a pattern late, for a shuffle. Each pattern has its own,
set with the **Swing** knob at the top of the Channel rack, right of its title; the
readout beside it shows the swing of the pattern in the pattern box.

- **The scale**: how much of each pair of 16ths (one 8th note) the first 16th takes. 50 % is
  straight, 66.7 % a triplet feel (2:1), 75 % dotted (3:1), the most it goes. A new pattern
  starts straight; a clip unlinked into a copy keeps its pattern's swing.
- **What moves**: only a note that starts exactly on the second 16th of a pair, the 2nd, 4th,
  6th… step of each bar. Notes on the beats and the 8ths, and notes placed between the steps in
  the piano roll, stay where they are. A moved note keeps its length, so it ends late too; a
  step's hit still ends where the next step starts.
- **Turning it**: drag left or right, 1 % per 4 pixels (0.1 % with Shift held); the mouse wheel
  moves it 1 % a notch (0.1 % with Shift). A double-click sets it straight again. You hear it
  change while you drag, and the whole drag is one undo step; each wheel notch is one.
- **What you hear**: with 96 ticks to a beat, the late note moves in whole ticks, so 13
  positions sound between 50 and 75 %: the second 16th plays from 0 to 12 ticks late, the first
  tick late at 52.1 %, 8 ticks (the exact triplet) at 66.7 %, 12 at 75 %. With the pointer on
  the knob, the hint bar shows how many ticks late it plays beside the per cent.
- **Drawn straight, played swung**: the step grid and the piano roll draw the notes where they
  are stored, on the grid; playback, plugins, MIDI out, renders and stems play them swung.
- **Exports carry it**: the song's MIDI file, a pattern's MIDI file and DAWproject put the late
  notes where you hear them, so another program plays the same groove.
- **Not swung**: notes you play live on the keyboard or a MIDI device, the metronome, and audio
  clips. A take of notes records them where you played them.
- **Older builds**: a Dawsome from before swing opens such a project and plays it straight, and
  saving it there drops the swing.

**Quantize with swing** (in the piano roll, Notes → Quantize…) swings the grid itself: every
second line of the grid sits late by the swing you choose there, and the notes move toward the
nearest line, as far as Strength says. While the dialog is open the piano roll previews each
choice on the notes as they were, with their old places drawn faint, and the dialog says how
many notes would land on another and merge; nothing changes until you press Quantize, and Cancel
leaves the notes as they were. Playback meanwhile plays the notes as they are, not the preview.

- **The Swing row**: under Strength, a slider from 50 % (straight) to 75 % (dotted) in steps of
  0.1 %, its value beside it, and a **Triplet** button that sets 66.7 %, the exact triplet (lit
  while set). It starts straight, and the dialog remembers it with the grid and the strength. On
  the 1/16 grid the late lines fall where the knob plays the second 16ths at the same per cent.
- **It moves the notes**: quantize writes the late ticks into the pattern, and the piano roll
  draws them there; one undo step puts them back. A note half way between two lines goes to the
  later one; with **Starts + ends**, each end moves toward its own nearest line.
- **It leaves the step grid**: the step grid lights only notes that start exactly on a step, so
  a note quantized late (8 ticks after its step, at 66.7 % on 1/16) no longer shows there; it
  lives in the piano roll.
- **Use one**: quantize with swing moves the notes; the knob moves only notes still on a
  straight second 16th. On one part, use one: the knob for step patterns, quantize for played
  parts you want to edit as you hear them.

## Dawsome Synth

Dawsome Synth is a small subtractive synthesizer built into Dawsome: two oscillators, mixed and
then filtered, shaped by two envelopes and an LFO. It is a channel of its own kind (its rack
row's hint and its window say Synth) and plays like any instrument: patterns, takes, the
computer keyboard, a MIDI keyboard with its sustain pedal, pitch bend and mod wheel.

- **Adding one**: in the Library, under Instruments → Plugins, Dawsome Synth is the first row
  (above the plugins found on the computer). Click it to hear a note, double-click it (or
  Enter) to add it to the end of the rack, right-click it to add it and open its window, or drag
  it onto the rack or a playlist track. It starts at its defaults (the Init preset).
- **Its window**: a double-click on its name in the rack. The synth's knobs in eight blocks,
  one per heading, laid out like a DJ's booth: a deck on each side (Osc 1 over Unison on the
  left, Osc 2 over the LFO on the right) and the mixer between them (Filter, Filter env, Amp env
  and Play, one under another). Under the left deck the LEVEL group (pan, volume, the output
  insert) as for any channel, one module as wide as the deck; under the right deck the Presets
  module (the Preset list and Save preset…); every column reaches down to one line, so no bare
  board shows. The window opens large enough to show the whole booth (924 × 516), and grows to
  that again each time it shows a synth channel; made smaller, the window scrolls and the
  blocks stay where they are.
- **The knobs** work as an effect's knobs in the mixer: drag left or right (Shift for fine), a
  double-click puts the default back, the value under each knob is in its unit, and a choice
  (the waves, the unison's voices, the LFO's shape) is a button that steps to the next value on
  each click. Each drag, reset or click is one undo step. Right-click a knob for Create
  automation clip (Show automation clip once it has one) and Link to controller… (the next knob
  moved on a MIDI controller takes it; Unlink controller once linked); an automated knob shows
  its automation's value and a dot, a linked one a small mark beside it. Every setting is saved in the project.

The settings, by heading (each knob's name in the window, then what it does):

- **Osc 1** and **Osc 2**, the two oscillators: **Wave** Sine, Triangle, Saw or Square
  (oscillator 1 starts as a saw, oscillator 2 as a square); **Width** the square's duty, 5 to
  95% (50% a plain square; only the square uses it, and it stays centred on zero at any
  width); **Octave** −2 to +2; **Semi** −12 to +12
  semitones; **Fine** −100 to +100 cents; **Level** 0 to 100%. The saw and the square are
  band-limited at their jumps (PolyBLEP), the triangle is not (its harmonics fall fast enough to
  keep its aliasing low). Under Osc 2, **Mix**: 0% is oscillator 1 alone (the default), 100%
  oscillator 2 alone, 50% both at half.
- **Unison**: **Voices** 1, 2 or 3 copies of each oscillator per note, their phases spread;
  **Detune** 0 to 50 cents, the distance between the lowest and the highest copy (10 by
  default); **Spread** 0 to 100%, how far the copies are panned apart (the outer ones hard left
  and right at 100%); the copies are added at the level of one. **Noise** 0 to 100%: white noise
  added to each voice, the same on both sides.
- **Filter**, a resonant low-pass per voice (the Filter effect's state-variable filter at 12 dB
  per octave): **Cutoff** 20 Hz to 20 kHz evenly in octaves, open at 100% (the default, where the
  filter passes the sound untouched while nothing moves it); **Resonance** Q 0.5 to 20, as the
  Filter effect's (10% is Q 0.72); **Env amt** −100 to +100%, how far the filter envelope moves
  the cutoff (8 octaves at full); **Key track** 0 to 100%: at 100% the cutoff follows the key
  note for note from C5 (key 60), so high notes stay as bright as low ones; **Drive** 0 to 100%:
  each note pushed into a soft clip after the filter (the Distortion effect's antialiased tanh,
  per note, so a chord's notes do not distort each other), warmer and grittier as it rises,
  the Distortion's Auto gain taking back what the clipping adds so it changes the sound more
  than its loudness (Saw Lead plays about 1.6 dB quieter at 50% and 2.5 dB at 100%); at 0% (the
  default) the sound passes untouched.
- **Filter env** and **Amp env**: **Attack**, **Decay** and **Release** each 1 ms to 10 s,
  evenly in decades (10 ms at a quarter of the knob, 100 ms at half, 1 s at three quarters), and
  **Sustain** 0 to 100%. The segments are exponential curves; the attack reaches full level in
  exactly its time, the release falls to silence in finite time and frees the voice. The amp
  envelope starts at 1 ms, 100 ms, 100% and 100 ms; the filter envelope at 1 ms, 100 ms, 0% and
  100 ms.
- **LFO**, one for the whole synth, running from Play: **Rate** 0.01 to 20 Hz evenly in
  octaves (2.99 Hz by default); **Shape** Sine, Triangle, Square or Saw; **→ Pitch** 0 to 12
  semitones of vibrato; **→ Cutoff** 0 to 100%, up to 4 octaves either way. The mod wheel adds
  up to a semitone of the LFO to the pitch, on top of **→ Pitch**.
- **Play**: **Glide** 0 to 1000 ms: a note started while another is held slides to its pitch
  from where the held note's pitch is, in a straight line in semitones (so every interval takes
  the glide's time); separate notes do not slide. **Volume** −48 to +6 dB (−6 by default).
  **Vel→level** 0 to 100%: at 100% a note's level follows its velocity all the way, at 0% every
  note plays full. **Vel→cutoff** 0 to 100%: softer notes are darker, by up to 4 octaves at the
  softest.

How it plays:

- **16 voices.** A note past them takes the voice that started first, without a click: the
  stolen voice keeps its filter and starts its envelopes from where they were.
- **Free-running oscillators.** A voice's waves run on from where its last note left them, as an
  analog synth's do, and Stop sets each voice to a point of the cycle of its own: the notes of a
  chord do not start in step (their first cycles pile up less), and a note played twice does
  not sound exactly the same twice.
- **Pitch bend** bends ±2 semitones (the window's Bend applies to samplers and sets, not to the
  synth). The **sustain pedal** holds the notes let go of until it lifts, as for every
  instrument.
- **Stop** silences it at once, as it does a plugin instrument.

**Presets**: the Preset list in the Presets module under the right deck lists the factory
presets, then yours.

- **Factory presets**: Init (every default: a saw, the filter open, attack 1 ms, decay 100 ms,
  sustain 100%, release 100 ms), Saw Lead, Square Bass, Sub, Pad, Pluck, Keys and Brass, built
  into the program.
- **Loading** one sets every setting at once, one undo step ("Load preset"): Undo gives back the
  sound before. While the synth sounds as a preset, the list shows that preset; once a knob
  moves it shows "Choose a preset".
- **Save preset…** opens a name box in its module: type a name and press Enter or Save. Names
  keep letters, digits, spaces, `-` and `_` (anything else is left out); a factory preset's name
  is refused, and a name you have used asks "Replace it?" first (Replace or Cancel). Esc closes
  the box.
- **Where**: each of your presets is a file, `~/.local/share/dawsome/synth-presets/<name>.json`
  (`%LOCALAPPDATA%\dawsome\synth-presets\` on Windows), listed in every synth channel of every
  project. The file holds `{"synth":"dawsome.synth","name":…,"params":{…}}` with only the
  settings that differ from their defaults, so a preset keeps sounding the same after a later
  version adds settings.

**Files**: a project with a synth channel is written as format version 9. Versions without the
synth refuse to open it, by its version, rather than open it without the synth's sound. In a
DAWproject export the synth is an instrument track with its notes and no device (the other
program plays them with an instrument of its own).

## What is included

- **Instrument sets**: two upright pianos (Upright Piano, and Upright Knight, re-voiced from
  VCSL's Knight recordings), four electric pianos (Electric Piano, and Dreamy EP, Turismo EP and
  Reed Piano, made for Dawsome by physical models, from no recording), a bass guitar, electric
  and synth basses, acoustic and electric guitars, a drawbar organ, a choir pad and a sweep pad,
  strings, a marimba, and acoustic and electronic drum kits, from the dawsome-kit repository
  (about 347 MB, at the commit `locks/kit.lock` pins); and seven electronic instruments made for
  Dawsome: two 808 basses, a synth bass, a lead, a pluck and two pads.
- **Starter kit**: twelve drums made for Dawsome (808 and 909 kicks, snare, clap, closed and
  open hi-hats, three toms, rim, cowbell, crash), built into the app.
- **One-shots and loops**: a folder of sounds the Samples section lists.
- **Dawsome Synth**: Dawsome's own synthesizer, with eight factory presets.
- **Surge XT**: the Surge Synth Team's synthesizer, release 1.3.4, as a CLAP plugin with its
  factory patches and wavetables; the Library lists it under Plugins like any other.
- **Licenses**: every sound is dedicated to the public domain under CC0 1.0: use it in songs or
  in software, change it, sell it, with no credit due. `licenses/SOUNDS.md` lists where each comes from.
  The programs themselves are GPL-3.0-or-later (below), and so is Surge XT with its factory data
  (`LICENSE-SURGE`; `SOURCES.md` says where its source is). In a release zip, those two and
  `NOTICES.txt`, `NOTICE`, `THIRD_PARTY.md` and `SOUNDS.md` are in `licenses/`. `NOTICES.txt` holds
  the license and copyright notice of every library built into the programs, word for word. What
  you make with it is yours.

## Build and run

Dawsome builds with stable Rust (edition 2021; tested with 1.93). On Windows, follow
`docs/windows.md`. On Linux it also needs a C and C++ compiler, clang with libclang, pkg-config, the
development files of ALSA, PipeWire, JACK and D-Bus, and Python 3 for the tests. For example:

```sh
# Debian, Ubuntu
sudo apt install build-essential clang libclang-dev pkg-config libasound2-dev \
    libpipewire-0.3-dev libjack-jackd2-dev libdbus-1-dev python3
# Arch (pipewire-jack provides JACK; on a host running JACK itself, jack2 does)
sudo pacman -S --needed base-devel clang pkgconf alsa-lib pipewire pipewire-jack dbus python
```

Then, from the repository:

```sh
cargo run --release -p dawsome-app          # the app
cargo run --release -p dawsome-app -- song.dawsome
scripts/install.sh                          # Linux: install for your user (see below)
```

On Linux, `scripts/install.sh` builds the release binaries and installs `dawsome-app` (the
window) and `dawsome` (the command line) into `~/.local/bin`, a menu entry and the icons into
`~/.local/share`, the project file type (`application/x-dawsome-project`, `*.dawsome`, in
`~/.local/share/mime/packages`; the menu entry opens it, so a double-click on a project in a file
manager opens it in the app; the desktop's MIME database is refreshed when `~/.local/share/mime`
keeps one, else the install says how), the instrument sets into
`~/.local/share/dawsome/instruments`, and keeps a
list of the files it put and the folders it made in `~/.local/lib/dawsome/`. It fetches the sets
first (`scripts/fetch-kit.sh`: the dawsome-kit repository at the commit `locks/kit.lock` pins, checked
file by file). Surge XT goes into `~/.local/lib/dawsome/clap/`, where the programs look for plugins,
when `scripts/fetch-surge.sh` has fetched it first (about 350 MB of downloads, each held to the
SHA-256 `locks/surge.lock` pins). `--prefix <dir>` installs elsewhere; `scripts/uninstall.sh` removes
exactly the files the install put, then each folder it made once nothing else is in it. Neither
a reinstall nor the uninstall touches your settings, your own sets or projects, or a plugin of
your own put in `~/.local/lib/dawsome/clap/`. On Windows, the two
programs run from the folder they are built or unpacked in, the sets in `instruments/` and
Surge XT in `plugins/` beside them; to open `.dawsome` files with a double-click, choose
`dawsome-app.exe` once under Open with (docs/windows.md).

The app draws with the GPU when it can, and in software otherwise. On Linux it plays through
PipeWire when it runs and through ALSA otherwise; on Windows through WASAPI. Settings → Audio
output chooses the device (PipeWire's outputs by the names the desktop gives them), and a
choice plays at once.

On a Wayland desktop the app's windows open through XWayland (X11) when the session has it, as
its plugins' windows always do: a Wayland compositor lets no program keep a window above
another, so the instrument, Settings, Help and parameter windows would go under the main window
at a click on it. On X11 they stay above it while the app has the keyboard, and stack as any
window once another program has it. `DAWSOME_WINDOW_SYSTEM=wayland` keeps the windows on Wayland
(they may then go under the main window); `DAWSOME_WINDOW_SYSTEM=x11` asks for X11 in a run
with script flags too, which otherwise keeps the toolkit's choice. Text is sharp where the
desktop lets X11 programs scale themselves (KDE Plasma: Display Configuration → Legacy
applications (X11) → Apply scaling themselves); a screen at another scale than the one X11
programs are given shows the windows a little softer.

## First steps

- **The toolbar's right end** holds the six panel buttons, then File, Edit and Help; what goes
  wrong (a missing sound, audio off) is said between the computer keyboard's switch and the
  panel buttons. The tempo reads one decimal, more only when set (120.0, 120.5, 120.125; type
  up to three), and it, the time signature and the position stand centred in their boxes.
- **Time signature**: the box right of the tempo, "4/4" to start: beats a bar over the beat's
  note. Drag it up or down, or scroll over it, for one beat more or less (1 to 24); hold Shift
  for the beat's note instead (4, 8 or 16: a quarter, an eighth or a sixteenth); click it to
  type one ("3/4", "6/8", "7/8", "12/8", "15/16"; Enter sets it, Esc leaves it). The tempo
  stays in quarter notes a minute whatever the signature, so 6/8 at 100 BPM clicks 200 eighths
  a minute, and a step stays a 16th. The signature sets where the bars and beats fall: the rack's
  steps and groups, the playlist's and the piano roll's grids and their Beat and Bar snaps, a
  pattern's length, the position (bar : step : tick with the bar's own steps), the metronome
  (a click every beat, a bar's first louder), the count-in (one bar), and what the exports and
  plugins are told. Changed, it changes no note and no clip: a pattern grows to the whole bars
  that hold every note it played, never shorter, and a clip keeps its length (one of a pattern
  now shorter plays it more times). It is one undo step, and the change is heard at once while
  playing. The box sets the signature the song starts in; while the song plays past a change
  (below), it shows the one there.
  - **A pattern's own**: right-click the pattern's name and choose Time signature… for its
    list: "Project's (4/4)" (it follows the project's), 3/4, 6/8, 5/4, 7/8, 12/8, 2/4, or
    Other… to type one. The pattern's steps, its piano roll's beats and its length are then its
    own, wherever its clips lie, and every clip of it follows (Unlink a clip first for a copy in
    another meter); it grows to the bars that hold its notes, never shorter. While it has its
    own, the rack's header shows it right of Bars ("3/4"; click it for the list). Played alone in
    pattern mode, its bars count the position, the metronome and the count-in; in the song the
    song's bars do. A clip whose pattern counts in another signature than the song where the
    clip starts says so after its name ("Verse · 3/4"), and its menu (Ctrl+right-click) offers
    Use the time signature here, which gives the pattern the song's signature there.
  - **Changes along the song**: right-click the ruler's numbers at a bar and choose a signature:
    from that bar on the song counts in it, and a flag with the signature stands in the ruler
    where the bar's number was. Right-click a flag to change it or remove it; drag it along the
    bars to move it (it lands on the bar line at or before the pointer). Bars after a change
    keep their numbers counting on; the playlist's lines, its Bar and Beat snaps, the position,
    the metronome, Record's count-in (one bar of the signature where it starts), the exports and
    the plugins all follow each change. A change sits on a bar line of the signature before it:
    when an earlier one moves, the changes after it settle onto their new bar lines (down to the
    one at or before them, or up when that would be the earlier change itself), and one undo
    puts every one back. At bar 1 the menu sets the signature the song starts in.

  A project with a signature other than 4/4, a pattern with its own or a change along the song
  is written as format version 10, which versions before 0.1.4 refuse to open rather than play
  in 4/4; a 4/4 project's file is as before.
- **Help** (at the right end of the toolbar, or F1) opens a guide for someone new to making music:
  what each part of the window is for and how to use it, a section a page, with pictures of the
  app.
- **The demo**: File → Open demo opens a short song made of the app's own synthesized sounds.
  A fresh install also lists it under the recent files.
- **A new document** starts with one pattern, an empty sampler channel, 8 playlist tracks and 16
  mixer inserts. "+ Instrument…" under the rack's rows adds a channel: an instrument set, a
  starter kit sound, a plugin or a sound file of yours ("Sample file…"); drop a file on a
  sampler row to change its sound, or anywhere else on the rack for a new channel.
- **Panels** open and close with the digits 1 to 5, or F5 to F9 (below), and share the window.
  Each keeps room for what it shows (the mixer every strip whole, 235 px); in a window too short
  for all of them the piano roll first shows fewer rows (down to five, its velocity lane always
  whole), then the panels scroll up and down. Drag the line between two stacked panels up or
  down to share the height between them (its grip lights orange while held); double-click it to
  put both back.
- **A panel in its own window**: hold the line over the channel rack, the playlist, the piano
  roll or the mixer and drag sideways instead (40 px, more than up or down): the line goes back
  where it was, lights orange along its length, an outline of a window follows the pointer and
  the hint bar says "release to pop the panel out". Let go there and the panel under the line
  leaves the stack for a window of its own, opened where you let go, as large as it was (or as
  you last left that window); the other panels share the main window as though it were closed.
  Drag back within the 40 px to resize instead, or press Esc to put the line back and do
  nothing. The window shows the panel exactly as in the stack, its menus inside it, and keeps
  above the main window as the other windows beside it do; drag it anywhere, to another screen
  too. While it has the keyboard, the keys act on that panel. Its close button puts the panel
  back in the stack, where it stacks and at the height it had. The panel's key or toolbar
  button brings its window to the front, or, pressed in that window, puts the panel back. The
  top panel of the stack has no line over it, so it stays docked; one panel per window, the
  Library never. A panel's own window is at least 480 px wide, the piano roll's at least 608, so
  its strip, folded all the way, still shows every control for most names. Its size and place
  are kept, and a panel out in its own window when Dawsome closes opens that way at the next
  start. Nothing dragged between windows: a clip or a file dropped on a panel's own window lands
  nowhere.
- **The pop-out button**: the small dim grip (two short lines, the dividers' grip in small) at
  the right end of the channel rack's, the playlist's, the piano roll's and the mixer's header
  (it lights as the pointer comes over it) does the same in one press:
  the panel opens in its own window where that window last was (the first time, where your
  system puts a new window, 1000 by 480). It works for a panel alone in the stack too, which has
  no line over it to drag. In the panel's own window the button is not there: close the window,
  or press the panel's key or toolbar button in it, to put the panel back.
- **Settings** (6 or F10, or the cog among the toolbar's panel buttons) opens a window of its
  own beside the main one, with four pages, chosen by the tabs along its top: **General** (MIDI
  input, the typing keyboard's octave, the hints, the zoom, the audio output and input, the
  input latency), **Keys** (the note layout and every shortcut), **Theme** (the theme, the
  accent and the piano roll's notes' colour) and **Music** (the project's key: a root, or "No
  key", and a scale; one undo step each, saved with the project). It opens at a fixed size, about half the main
  window's width and two thirds of its height as the main window is at that moment, and cannot
  be resized; it opens again where it was last. In a wide window the General page uses the
  width: two columns from 800 pixels (the audio input and the input latency on the right),
  three from 1200 (the audio output in the middle). Its pages scroll, and Esc, its close button
  or the same key closes it from any page; it opens again on the page shown last.
- **Reset to defaults**, at the foot of Settings → General, puts the looks and the layout back as
  a first start has them: the zoom, the theme, the accent and its Lock, the notes' colour, the
  open panels (the Library, the channel rack, the playlist and the mixer, none in a window of
  its own), the heights the
  lines between panels were dragged to, the playlist's and the piano roll's zoom, the playlist's
  lane height, the piano roll's Follow, the Library's folded groups and the hint bar. Your MIDI
  inputs, audio devices, input latency, keys, the piano roll's Loop and the other windows'
  places stay. It asks first:
  the first press turns it into "Press again to reset" for three seconds (or until the pointer
  leaves it), and only a second press resets.
- **Zoom** (Settings → General → Display → Zoom, or Ctrl+= and Ctrl+-, Ctrl+0 back to 100 %) makes the
  text and controls of every window larger or smaller, the main window and every window beside
  it alike, on top of the display scale your system sets: 50 % to 200 %, a step of 10 % at a
  time, with 75, 125 and 175 % between (125 and 175 % match the display scales Windows offers).
  The toolbar says "Zoom 125 %" for two seconds after each step; a double-click on the value in
  Settings sets 100 %. The zoom is kept for the next start, and each window keeps its size on
  the screen: a larger zoom shows less in it, larger. Plugins' own windows keep their size: the
  zoom does not reach them (they are told the desktop's scale as they open).
  Every window draws its text in the font Dawsome ships (Inter), the same on every system, in a
  few sizes: 12 px for labels, buttons and list rows, 13 for running text and menus, 14 for the
  panels' titles ("Channel Rack", "Playlist", "Mixer", "Library") and the piano roll's channel
  name, 16 for titles and the toolbar's readouts, 11 for numbers; each panel's first control
  stands 48 px after its title. Controls take a press 24 pixels across
  (Settings' rows are 24 px with 14 px boxes).
- **Theme** (Settings → Theme) sets the colours of every window as one set, one of five, their
  keys in one row, each with a swatch of its set (its panel and its accent, two small squares,
  edged in the theme's light edge colour so a dark swatch shows on a dark page) before its name:
  **Slate**, the default, darker and cooler than Graphite, its text brighter, its accent a
  violet; **Graphite**, the look Dawsome had first, its accent an orange; **Gilt**, gold leaf
  on deep chocolate (the lit edges, the knob rings and the fader caps in gold, its accent a
  teal; an audio clip's body a shade lighter than elsewhere, so it reads apart from the brown
  lanes); **Garnet**, rose gold on deep plum, its accent a gold; **Fjord**, ice blue on deep
  navy, its accent an amber. A theme changes the panels, the text, the lines, the piano keys and
  the accent. Every theme writes labels of live information ("Bars", "Snap", group names, hints) in
  a grey that reads at 4.5:1 or more on its panels, and what cannot be used now (a button with
  nothing to do, an unplugged device) in a dimmer one; the channel colours, the clips,
  the notes, the lights, Record and the meters keep their colours in every theme, so what they
  tell you stays the same. Every window changes at once, the ones beside the main window and the
  Help window too, and the theme is kept for the next start. A theme this version does not know
  (one a newer version kept) shows Slate and says so in the toolbar.
- **Colours** (Settings → Theme, under the theme's keys): a menu over one colour wheel chooses
  what the wheel sets, **Accent** (as it opens) or **Piano roll notes**.
- **Accent** (Settings → Theme → Colours, the menu on Accent) makes the accent, the colour
  of what is lit and selected (lit buttons, ticked boxes, the playhead, selections, slider
  fills), any colour you like. Drag round the ring of the colour wheel for the hue, and in the
  square inside it for how strong (to the right) and how bright (up) it is; every window
  follows as you drag, and the colour is kept when you let go. Or type a colour as #RRGGBB in the
  box beside the wheel and press Enter; anything else is refused, and the line under the row says
  how to write one. The swatch left of the wheel shows the accent drawn now. **Theme's own** puts
  each theme's accent back (its key is lit while it shows). Choosing another theme (or a theme
  on the command line) gives that theme's own accent in place of yours, unless **Lock**, beside
  the menu while it is on Accent, is on (its word lit in the accent): then your colour stays over
  every theme you choose. The lock changes no colour by itself, **Theme's own** leaves it as it
  is, and **Reset to defaults** turns it off with the accent. A colour that is hard to see on the
  theme's panels, under 3:1 contrast, gets the note "Low contrast on this theme's panels" under
  the row, and is still yours to keep. The channel colours, the clips, the notes, the lights,
  Record, the loop range and the meters keep their colours whatever the accent.
- **Piano roll notes** (Settings → Theme → Colours, the menu on Piano roll notes) draws the piano
  roll's notes and their velocity stems in a colour of your own instead of each channel's: the
  wheel, the hex box and the swatch work as for the accent, the notes following as you drag.
  The other channels' notes shown faintly, the rack's steps and the playlist's clips keep their
  channel colours. **Channel's own** gives each channel its colour back. A colour under 3:1
  contrast on either of the roll's row tones gets the note "Low contrast on the piano roll's
  rows", and is still yours to keep. The colour is kept for the next start.

## Keys

| Key | Does |
|-|-|
| Space | play / stop |
| Shift+Space | the piano roll's Play / Stop (while the roll has the keys) |
| L (Shift+L while the computer keyboard plays notes) | pattern or song mode |
| 1, 2, 3, 4, 5, 6, 7 | channel rack, playlist, piano roll, mixer, Library, the Settings window, the Meters window |
| F5, F6, F7, F8, F9, F10 | playlist, channel rack, piano roll, Library, mixer, the Settings window |
| F1 | the Help window |
| Ctrl+= (or Ctrl+Plus), Ctrl+-, Ctrl+0 | zoom every window a step larger, a step smaller, back to 100 % |
| Ctrl+Z | undo |
| Ctrl+Shift+Z, Ctrl+Y | redo |
| Ctrl+A | select all notes in the piano roll |
| Ctrl+B, Ctrl+D | duplicate the selection one selection length later |
| Ctrl+E | split the selected clips at the song marker, or the clip under the pointer |
| Ctrl+Shift+E | chop the selected audio clips at every line of the snap |
| M (Alt+M: where the cursor is, not snapped) | in the sample editor: a slice marker at the cursor |
| Ctrl+Shift+X | crossfade the two selected audio clips that overlap on a track |
| Ctrl+Shift+W | warp markers on the selected audio clip: warp mode on or off |
| Ctrl+Shift+Q | quantize audio: the selected audio clips' hits moved onto the snap |
| Delete, Esc | delete the selection, clear the selection |
| Up, Down (Shift: an octave) | piano roll: move the selected notes a semitone |
| Left, Right | piano roll: move the selected notes by the snap |
| Ctrl+C, Ctrl+X, Ctrl+V | piano roll: copy, cut and paste notes |
| Enter | open the selected plugin channel's window |
| Ctrl+L | play the selected channel into the mixer's selected insert |
| R (Shift+R while the computer keyboard plays notes) | arm recording |
| Ctrl+P | count-in on or off |
| Ctrl+Shift+R | Capture: the notes played in the last 30 s into notes |
| Ctrl+T | computer keyboard as a piano (A is C5, middle C; Z and X an octave down and up; Tab sustains; Backspace ends every note) |
| Arrow keys | move through the Library's sample folders (while the Library has the keys) |
| Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+Shift+S | new, open, save, save as |

With the mouse: Alt+drag an audio clip's right edge stretches its sound to fill the new length
(a plain drag trims, adding silence when longer); Ctrl+Shift+drag an audio clip's body slips
its audio inside it; Alt+wheel changes the playlist's track
height; a double click puts a fader back to unity and a pan back to the center; a double click
on a note deletes it and a right click opens the notes menu; on a playlist clip a right click
deletes it, Shift+right-click mutes it and Ctrl+right-click opens its menu (a pattern clip's:
unlink, link back; an audio clip's, which selects it first when it is not selected: Split where
the menu opened, Chop at the snap, Split at markers, Crossfade, Quantize audio and Edit sample…,
each with its keys, dim with the reason in the hint bar where it cannot act).
The piano roll's keys (the arrows,
Delete, Ctrl+D, C, X, V and A) act on it after a click in it, or while the cursor is over it with
notes selected, even while the computer keyboard plays notes. In the sample editor's window,
Space plays the selection, Delete deletes it, Ctrl+A selects the whole sound, M adds a slice
marker at the cursor (Alt+M: not snapped to zero) and Esc clears the selection, then closes the
window; a double-click on an audio clip opens it.

## Command line

```sh
dawsome render song.json song.wav --song --bars 8     # or song.mp3; --bits 16|24|32f
dawsome render song.json cd.wav --bits 16 --no-dither # 16 bits rounded plainly, no dither
dawsome render live.json live.wav --input-feed take.wav   # input channels play take.wav
dawsome render song.json bass.wav --pattern Verse --channel Bass --once
                                                      # one channel's notes of a pattern, once
dawsome render song.json song.wav --song --bars 64 --report loudness.json
                                                      # and how loud it is, as JSON
dawsome scan                                          # find CLAP and VST3 plugins
dawsome smf-import song.json melody.mid out.json --pattern 1 --channel 2
dawsome smf-export song.json melody.mid --pattern 1 --channel 2
dawsome export-midi song.json song.mid                # the whole song, a track per channel
dawsome export-stems song.json out/ --bits 24         # out/song stems/01 Track 1.wav ... master.wav
dawsome export-dawproject song.json song.dawproject   # for Bitwig Studio, Studio One, Cubase
```

`dawsome` with no arguments prints every option. A render plays the project through the same
engine path the app plays it through, so the file holds exactly what you hear. `--pattern NAME`
renders that pattern instead of the first; `--channel NAME` plays only that channel's notes of
it, as the piano roll's Play does (its sound through the mixer as ever), and `--once` plays it a
single time, so the file is one pass long. `--bars` counts bars of the meter that plays: the
song's, across its changes, with `--song`, a pattern's own otherwise (a 3/4 bar is 288 ticks, a
4/4 one 384).

`--report FILE` measures the render as it is written and saves the result to FILE as one line of
JSON: `{"format":1,"sample_rate":44100,"frames":2822400,"seconds":64.0,"integrated_lufs":-14.2,
"loudness_range_lu":5.3,"true_peak_dbtp":-0.1,"sample_peak_dbfs":-0.3,"non_finite_samples":0}`. The
integrated loudness is the whole render's, in LUFS, measured as ITU-R BS.1770-5 and EBU Tech 3341
say (K-weighted, gated in 400 ms blocks): streaming services turn songs to about −14 LUFS, broadcast
in Europe to −23. The loudness range (LU, EBU Tech 3342) says how far the loud and the quiet parts
lie apart. The true peak (dBTP) is the highest point of the wave between the samples too, which can
lie above the sample peak (dBFS) after a limiter, and is never reported below it; keep it under −1
dBTP for files that will be turned into MP3 or AAC. A value is `null` where there is none: silence,
or a render shorter than the 400 ms a block needs (3 s for the loudness range). `non_finite_samples`
counts samples of the render that are not numbers (NaN or infinite, which a broken plugin can make):
each is measured as silence, the program prints a warning, and a count above 0 means the file holds
them too. The numbers are those of the frames as rendered, before a 16-bit, 24-bit or MP3 file
rounds them; measuring changes no byte of the file. For any tone from 20 Hz to 20 kHz, the readings
are within 0.01 LU of the standard's filter at 44.1 and 48 kHz and up to 0.05 LU low at 88.2 kHz and
above; a project rate below 44.1 kHz can read high, by up to 0.1 LU at 22.05 kHz, 0.3 LU at 11.025
kHz and half a unit (0.51 LU) at 8 kHz.

`dawsome-app --help` lists the app's own options, among them those for scripted runs
(screenshots, `--window-size`): `--window-position <x>,<y>` opens the main window with its
top-left corner there, in the desktop's logical pixels (on another monitor, say), on X11 and
Windows only; on Wayland, where the compositor places every window, it is ignored with a line
saying so.

## Jam

A Jam writes a pattern for the instruments on the rack: drums, a bass line, chords and a melody,
in the project's key, from a genre's rules and a seed. The same seed writes the same pattern, on
any machine, in the app and on the command line. The chords, bass and melody move by octaves
into the keys their instrument plays (in the app, the keys an instrument set's zones cover; on the
command line, `--range`), and a note that no octave of fits there is left out; drums never move.
A melody on a set of keys (an organ among them), pads or strings is held, each note lasting to
the next one in its bar, since those sounds hold rather than die away; leads, plucks, bells and
every other sound play the genre's rests and short notes (on the command line, `--sustained N`
holds channel N's melody).

In the app:

- **Start a Jam**, at the right end of the channel rack's header, opens a prompt over the window
  that lists the rack's channels in order, each with a tick and the part it plays, found from its
  instrument: a drum set drums (the General MIDI keys; the kit's electronic drums its own: kick
  28, snare 38, closed hat 56, open hat 46; its acoustic drums General MIDI's without the clap),
  a bass set the bass, keys, pads, guitars and strings the chords, a synth set, mallets and
  Dawsome Synth the melody, and a sampler playing a starter-kit drum (by its sound's name, else
  the channel's) that one voice at the sound's own pitch: Kick… the kick, Snare, Clap, Hat
  closed, Hat open, and Tom…, Rim, Cowbell and Crash the perc. A channel with no part found is
  unticked and says "pick a role"; one that plays no notes (an audio or input channel) is listed
  dim. The menu changes a part, and picking one ticks the channel. Next opens the Jam window on
  the channels ticked; Cancel or Esc closes the prompt. The button is greyed, its tip saying why,
  while the project is not in 4/4, its PPQ is not a multiple of 8, or the rack is empty and the
  instrument sets that come with Dawsome are not installed.
- **The genre's sounds**: with the instrument sets that come with Dawsome installed, the prompt
  also offers **Use the genre's sounds**, ticked when no channel on the rack has a part found
  (an empty rack among them). Ticked, Next adds the genre's band to the end of the rack, one
  undo step, each channel named as the Library names its set: a drum set, a bass, a chords and
  a melody instrument picked for the genre (Lo-fi: Acoustic Drums, Electric Bass, Dreamy EP and
  Acoustic Guitar; Boom bap: Acoustic Drums, Bass Guitar, Upright Knight and Strings; Trap:
  Electronic Drums, Bass 808 low, Pad warm and Marimba; Drill: Electronic Drums, Bass 808 high,
  Upright Piano and Choir Pad; EDM / house: Electronic Drums, Synth Bass, Drawbar Organ and
  Pluck; Phonk: Electronic Drums, Bass 808 low, Sweep Pad and Lead; Afrobeats: Acoustic Drums,
  Bass synth, Electric Piano and Electric Guitar). For each part the first row playing it (not
  locked) switches to the genre's instrument, and a part no row plays gets a row of its own;
  your channels stay on the rack as they are. Each genre also has its own keys on the two drum
  sets that come with Dawsome, played whatever the rack holds: on the electronic drums Trap and
  Phonk play the 808 kick (key 24), Drill the short bd_sone (34), EDM / house bd_haus (30), and
  each takes sn_dub (39) as its clap; on the acoustic drums the genres with a clap take the
  rimshot (40), Afrobeats the pedal hat (44) as its shaker and the high tom (48) as its perc,
  Phonk the ride bell (53) as its cowbell.
- **The Jam window** is a window of its own, as Settings is, 600 by 560 at a zoom of 100 % (it
  grows with the zoom), which you cannot resize; on a screen with less room than that (its
  height less 80 for the title bar and a desktop panel) it opens smaller, down to 420 by 400,
  and its channel table scrolls. On X11 (and Windows) it opens over the Library's column at the
  main window's left edge, under the toolbar with room for its own title bar; on Wayland the
  window manager places it, as it places every window there. At its top, the settings in two
  columns: **Genre** (Lo-fi, Boom bap, Trap, Drill, EDM / house, Phonk, Afrobeats), **Tempo**
  (the genre's while **Auto** is ticked; unticked, the tempo typed, starting at the project's)
  and **Bars** (4 or 8) on the left; **Key** (a root, C to B, and its scale: the project's key
  when it has one, else A minor), **Swing** (the genre's, 50 % to 75 %) and **Seed** (with a die
  beside it that puts a fresh seed in the field for the next roll, rolling nothing) on the
  right. Under them, while the sets that come with Dawsome are installed, **Genre's sounds**:
  ticked, a new genre swaps the instrument of each row playing a channel the Jam added (not
  locked, not switched by hand, still playing the set the Jam gave it) for the new genre's,
  the rolled parts moved onto it at once, one undo step; unticked, a new genre changes no
  instrument. Ticking it puts the genre's band in as the prompt's Next does. Then the **Roll**
  button across the window, with a line under it saying what a
  roll does now. Then the channel table, a row per channel in the rack's order: its instrument
  (a menu), its part (a menu: Drums, Bass, Chords, Melody), **Lock**, its own die and **×**; and
  last **+ Add instrument…**, a menu of the rack's channels not in the Jam, each with the part
  it would play (the one found for it, else Melody). At the foot: **Send to playlist**,
  **Accept** and **Close**.
- **Changing the instruments**: picking another channel in a row's instrument menu moves that
  row's part to it at once (the Jam pattern written again, one undo step): the same notes,
  moved by octaves into the keys the new instrument plays, a melody held or cut back as the new
  instrument holds notes or not, drums on its own drum keys (a voice it has no key for drops
  out); nothing is drawn again, so the part is the one the seed writes for that channel. **×**
  takes a channel out of the Jam and its part out of the pattern at once, one undo step. A
  channel added, or a row's part changed, plays from the next roll: until then its row says
  "roll to hear". Before the first roll, and after Accept, these change only the rows.
- **Roll** writes the Jam as one undo step: the first roll adds a new pattern "Jam N" and
  selects it in the pattern box, each roll after that replaces that same pattern, and **Accept**
  keeps it, so the next roll adds the next new pattern. A roll sets the project's key and tempo
  (with Auto ticked, one drawn inside the genre's range; else the one typed) and the pattern's
  swing, and plays nothing by itself: press Play. Each genre has a few ways of playing each part
  (kick patterns, hats, chord rhythms, bass shapes, melodies) and six chord progressions a mode,
  and a roll picks one of each, so two rolls can sound far apart. Each roll takes a fresh seed
  from the clock, shown in the **Seed** field; type a seed there and Roll writes
  that roll again, as `dawsome jam --seed N` does with the same genre, key, bars and roles. **Send to playlist**, beside Accept, places a clip of the Jam
  pattern on the playlist from the bar line at or before the song position (the playhead while
  the song plays, else where it plays from), on the first track free there, else on a new track,
  as one undo step. **Close**, Esc or the window's close button leave what was rolled, a
  pattern like any other; the channels the genre's sounds added leave the rack with the window
  only while they are exactly as the Jam left them (a band never rolled, or an instrument
  switched away from): no note in any pattern, no automation, and the Jam's set, name, volume,
  pan, mute and mixer routing. That is one undo step that Undo takes back. A channel with
  notes, or one you renamed, turned up or down, panned, muted or routed, stays. Accept adds no undo step: an Undo after it takes back the last
  roll, and the band's channels stay.
- **Lock** keeps a channel's notes: a roll writes every part from the new seed, then puts the
  locked channels' notes back from the roll before (repeated or cut to the bars). A channel's
  die rolls that channel alone, keeping every other one the same way. While a kept channel plays
  chords, bass or melody, the roll passes over seeds until one picks the chord progression the
  kept part was written over (within 64 seeds), so the parts fit. In trap the kick loops every
  two bars (the last bar may add a pickup) and the bass (the 808) plays on the kick: its notes start on
  the kicks and hold to the next one, and it is laid after the kept parts are back, so rolling
  the 808 alone, or with the drums locked, follows the kick the pattern keeps. A kept 808 stays
  as it was: after rolling the drums alone, roll the 808 too to put it back on the new kick.
  With no kick in the Jam, the 808 plays its own shapes.
- **The piano roll** shades the keys outside the project's key, rows and keyboard both, while its
  own Scale chooser is off; with a scale chosen there, that scale's shading shows instead. A
  project without a key shades nothing.

```sh
dawsome jam song.json out.json --genre lofi --key A --scale minor --seed 1 \
    --role 1=drums --role 2=bass --role 3=chords --role 4=melody --auto-tempo
```

- **The pattern**: a new pattern named "Jam 1" (the next number no pattern has) after the
  others, 4 or 8 bars (`--bars`, 4 by default), with the genre's swing. The other patterns stay
  as they are. The project must be in 4/4, and its ticks per quarter note (`ppq` in the file)
  a multiple of 8, so a hat roll's 32nd notes fall on whole ticks (every new project has 96).
- **Genres**: `lofi`, `boombap`, `trap`, `drill`, `house` (or `edm`), `phonk` and `afrobeats`.
  `--auto-tempo` also sets the project's tempo to one the seed draws inside the genre's range:
  lo-fi 65 to 95 BPM, boom bap 80 to 100, trap 130 to 160, drill 138 to 146, house 120 to 130,
  phonk 130 to 150, afrobeats 98 to 112.
- **Key and scale**: `--key` takes a root (`C`, `F#`, `Bb`) and `--scale` one of `major`,
  `minor`, `dorian`, `mixolydian`, `harmonic-minor`, `pentatonic-major` and `pentatonic-minor`.
  The key is saved in the project; without the two flags the Jam writes in the key the project
  already has. Chords stack thirds of the scale (a pentatonic key's chords come from its major or
  minor scale), the bass plays their roots and fifths, and the melody keeps to the key's
  pentatonic.
- **Roles**: `--role N=ROLE` gives the channel whose `id` is N in the project file a part to
  play: `drums` (the General MIDI keys: kick 36, snare 38, clap 39, closed hat 42, open hat 46,
  perc 37), `drums:kick=24,snare=31,chat=40` (only the voices named, on those keys; the voices
  are `kick`, `snare`, `clap`, `chat`, `ohat` and `perc`), one voice alone for a sample channel
  (`kick`, `snare` … `perc`, played at the sample's own pitch), `bass`, `chords` or `melody`. A
  channel without a role plays nothing in the Jam. The channels play in rack order whatever
  order the flags come in, so a seed writes the same pattern however they are typed.
  `--range N=LO-HI` gives channel N's instrument its keys, LO to HI (0 to 127, the lower first).
- **The seed**: `--seed N`, any whole number (1 by default). Another seed is another roll.
- **`--print`** writes the pattern as JSON to standard output: the genre, key, bars and seed,
  the chords' scale degrees, the tempo drawn, the genre's swing, which variant of each part
  played (counted from 1, in the order `crates/engine/src/jam/genres.json` lists them), and each
  channel's notes (tick, length,
  key, velocity from 0 to 1; a drum hit has length 0) with how many its range left out
  (`dropped`).

A project with a key is saved as format version 11, which versions before 0.1.5 refuse to open
rather than drop the key; a project without one saves as before.

## Taking a song to another program

No music program opens another's own project files, so File has three exports that other
programs read, each followed by a report (shown, and written beside the export as
`<file>.report.txt`) of what did not carry over:

- **Export song as MIDI…**: one MIDI file (type 1) every program opens: the tempo, the time
  signature and each change of it along the song, and a track
  per rack channel named after it holding its notes as the playlist plays them (repeats, clip
  offsets, notes cut at a clip's end). A MIDI file holds notes only: the sounds, the mixer,
  automation and audio clips stay behind (an audio channel's track is empty).
- **Export stems…**: a WAV file per playlist track (`01 Track 1.wav` …) and `master.wav`, all the
  song's length, in `<project> stems/`; each is the song with the other tracks' clips muted, so
  they line up from the start (and add up to the master, unless an effect such as a compressor
  hears several tracks at once). Every program reads them; nothing is editable as notes any
  more.
- **Export DAWproject…**: a `.dawproject` file, the open format Bitwig Studio (5.0.9 and later),
  Studio One (6.5 and later) and Cubase (14 and later) open: a track per rack channel with its
  volume, pan and mute, the tempo, the time signature and its changes along the song, the pattern clips as note clips, the audio clips with their files packed
  inside, muted clips kept switched off, and a CLAP instrument (Surge XT) as that plugin with its
  saved settings. Samplers and instrument sets have no counterpart in the format (their tracks
  come without an instrument; the report names each sound file), and the mixer's inserts and
  effects, automation, clip gains and stretch modes stay behind. A program that does not read
  DAWproject takes MIDI and stems.

## Where things are kept

- Projects are single JSON files; sample paths are stored relative to the project's folder when
  the sound lies under it.
- Settings, recent files and the Library's sample folders: `~/.config/dawsome/`.
- The demo, the starter kit (written there the first time one of its sounds is played or
  dragged) and the recordings of documents not yet saved: `~/.local/share/dawsome/`.
- Your Dawsome Synth presets: `~/.local/share/dawsome/synth-presets/`, a file each.
- Instrument sets of your own: `~/.local/share/dawsome/instruments/`, a folder each (an .sfz,
  its sounds, and a `set.json` naming the set and its maker). A folder there of the same name as
  an installed set plays in its place. SFZ files in your sample folders list under My
  instruments.
- The plugin catalogue, stretched or converted audio and the edited sounds of long files:
  `~/.cache/dawsome/`.
- Autosaves of untitled documents: `~/.local/state/dawsome/`; a saved project's autosave sits
  beside it (`song.autosave.dawsome` for `song.dawsome`, `song.autosave.json` for `song.json`).

The `XDG_*` variables move these folders as usual; `DAWSOME_CONFIG_HOME`, `DAWSOME_DATA_HOME`,
`DAWSOME_CACHE_HOME` and `DAWSOME_STATE_HOME` move them on every platform. Windows keeps them in
`%APPDATA%\dawsome\` and `%LOCALAPPDATA%\dawsome\` (see `docs/windows.md`).

## Limits

- Linux and Windows. On Windows the audio thread runs at normal priority, and building needs
  the MSVC tools and LLVM; `docs/windows.md` has the build steps, the cross-build from Linux and
  the details.
- On Linux the windows open through X11 (XWayland on a Wayland desktop, unless
  `DAWSOME_WINDOW_SYSTEM=wayland`, where the pop-out windows, a panel's own window among them,
  can go under the main one: a Wayland desktop decides how windows stack). A
  plugin's own window, CLAP's or VST3's, opens through X11 in either case. As it opens, Dawsome
  tells the plugin the scale its window is drawn at: the desktop's, the one Dawsome's own windows
  get (under X11 one scale for every screen, about 1.7 for a 4K screen set to 170 %), so a plugin
  that takes it is drawn as large as the rest of the desktop; one that does not keeps its own
  scale. Dawsome's zoom (Settings → Zoom) does not apply to plugin windows: they are the plugin's
  own drawing, not Dawsome's. The typing keyboard keeps playing while a plugin's window has the
  keys: each key plays the note it plays in Dawsome's own windows and still reaches the plugin,
  and the plugin keeps its shortcuts (chords with Ctrl, Alt or the Windows key, the Super key on
  Linux) and Esc. A plugin without a window opens its parameter window. A
  plugin installed as both CLAP and VST3 is listed once, as CLAP (a project naming its VST3 build
  still plays it). VST3 on Windows, its windows included, is built but not yet tried on a Windows
  machine. No LV2 or LADSPA. Plugin latency is shown, not compensated: a VST3 plugin's parameter
  window, its rack or effect hint and a render name the delay it reports.
- One note at a time acts within one channel: there are no cut groups across channels (an
  open hi-hat cut by a closed one), and a plugin's or a MIDI out's notes are its instrument's to
  end.
- Files dropped from another program (a file manager): a window on Wayland itself gets none, as
  the toolkit (winit 0.30) takes no drops there; add their folder to the Library and drag them
  from there, or use File → Import audio…. On X11 (XWayland too) and Windows a drop carries no
  position of its own, so the app asks the window system where the pointer is over its window and
  lands the file there (on Windows built, not yet tried on a Windows machine); when it cannot say, it lands where the window last saw the
  pointer, and when it saw none, at the song position on a free track. Under XWayland a drop from
  another X11 program has been checked; one from a Wayland program, which the desktop passes on
  to X11, not yet.
- One tempo per project. A MIDI file's own time signature (and its changes) is not applied when
  it is imported.
- The sample editor's edits belong to a channel's sound: every clip of the channel plays them,
  and one clip cannot be edited alone yet. It has no markers, slicing or loop points, no copy and
  paste of audio, and no pitch or time change of a part (planned for later). A project holding
  edits is written as format version 8, which older builds refuse to open rather than play the
  files unedited. An edited sound kept in the cache is told from a replaced file by the file's
  size, its time and its first and last 64 KiB: a file changed only in its middle, at the same
  size and time, plays as cached (as does a stretched clip of an unedited file changed at the
  same size and time) until the cache (`~/.cache/dawsome/`) is cleared.
- A take of the line in is placed earlier by the input's latency once Settings → Input latency
  has measured it (loop a cable from the output into the input and press Measure) or it is set
  there by hand; until then such takes land late by it, typically 10 to 40 ms. Plugin latency is
  still not compensated. An input channel is heard a few buffers behind (its window says how
  far). An input device that does not offer the project's sample rate runs at a rate of its own
  and is resampled to the project's, both as it is heard and as a take is written; its channels
  are then heard a little further behind.
- The Limiter catches each peak on its own sample, with no lookahead (so no latency): it holds
  the samples under its ceiling, not the true peak between them, which an MP3 encoder or a
  converter can raise a little past it. Projects made before it keep their masters without one.
  When more sound at once than the player holds (128 instrument zones from patterns and 32
  played live, 64 sampler notes and 16 played live, over all channels), the oldest is cut off
  at once, not faded out.
- Pitched sounds are read by 4-point Hermite interpolation; there is no windowed-sinc read, so a
  note far above its sound's root still folds a little of its highs back below. The Density
  saturator runs without oversampling.
- An AIFF or AIFC file cut short (a recording stopped part way, a partial copy) does not open,
  where 0.1.6 played what it held; a WAV, FLAC, MP3 or Ogg file cut short plays what it holds.
  FLAC of more than 24 bits per sample does not open.
- The built-in effects and Dawsome Synth take each new setting at once, with no smoothing: fast
  automation of a filter's cutoff or a distortion's drive can be heard stepping. The synth's
  filter is not turned down as its resonance rises (the Filter effect's is), so a high
  resonance makes it louder at the cutoff. The delay's time is the
  exception: a change fades from the old echo to the new over 30 ms instead of jumping, so
  turning Time while it sounds does not click.
- The 16-bit dither is plain TPDF, with no noise shaping, and silence is dithered too: a silent
  stretch of a 16-bit file holds noise one step high (−90 dBFS peak, −96 dBFS RMS; `--no-dither`,
  or Dither Off in the export dialog, for digital silence). Every file's dither starts from the
  same seed, so the same project gives the same bytes each time, and 16-bit stems summed back add their dither alike.
  24-bit and 32-bit float files are never dithered.

## Contributing and license

See `CONTRIBUTING.md` for how to build, test and send changes.

Dawsome is free software: you can redistribute it and/or modify it under the terms of the GNU
General Public License as published by the Free Software Foundation, either version 3 of the
License, or (at your option) any later version. It is distributed without any warranty; see
`LICENSE` for the full text and `licenses/NOTICE` for the copyright notice. Code ported from Airwindows,
the libraries built in and the bundled Surge XT keep their own licenses, listed in
`licenses/THIRD_PARTY.md`. The real plugins some tests load when they are fetched (Surge XT's VST3
bundles, Dexed, JS80P and DPF-Plugins' 3-Band EQ, under the GPL-3.0, LGPL-3.0 and ISC licenses:
`scripts/fetch-surge.sh --vst3`, `scripts/fetch-vst3-test-plugins.sh`) are test inputs only and
never part of a release.

VST is a registered trademark of Steinberg Media Technologies GmbH.
