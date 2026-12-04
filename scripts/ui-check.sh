#!/usr/bin/env bash
# Headless UI check. Needs a graphical session (Wayland or X11).
# 1. F1 with the rack: probes the centers of the 16 step buttons in row 1 (positions from
#    crates/app/src/ui/layout.rs): steps 1, 5, 9 and 13 must be lit, the other 12 unlit.
# 1b. The new document (no --load) with the rack: the Sampler row lights no step, and the rack's
#    header shows "−", "+", "+ Instrument…" and the bar count holding a number (positions from
#    crates/app/src/ui/layout.rs).
# 1c. The toolbar's panel buttons (positions from crates/app/src/ui/toolbar.rs, colors of
#    its palette): on F1's shot (the rack alone) the rack's icon is lit and the other five
#    are not; with the Library, the rack, the playlist and the mixer open (a first start's
#    panels) those four are lit, its layout dumped and checked (tests/scripts/layout_bounds.py:
#    at 560 px the stack scrolls 11 px, as ui::panels' first-start test works it out). Both at
#    1080 px wide: the panel buttons show from 1049.292 px since the time signature stands
#    beside the tempo (they showed from 1001.292, and these stages were 1024 px wide).
# 1g. The toolbar on F1's shot (1000 px) and on the Library, the rack and the playlist at 1920 px
#    (positions from crates/app/src/ui/toolbar.rs): inside each group's left edge and across
#    each line between two groups, what is drawn runs from y 9 to y 55, the groups' one height.
#    At 1920 px the groups stand left, packed (the same layout function lays them out).
# 1h. The toolbar's panel icons keep their size at any width: 11 px across in 25 px buttons on
#    F1's shot at 1080 px, at 1920 px and on F1's toolbar at 2560 px drawn offscreen with the
#    software renderer (app::tests::toolbar_shots). Why offscreen: the app fits its window to
#    its monitor, and this desk's side screens, where test windows open, are 1920 px wide; the
#    same 2560 px shot is probed as in 1g too.
# 1d. The starter document (tests/fixtures/a6_starter.json, what a new window and File → New
#    start with where the kit can be written) with the kit copied into the data folder and the
#    rack alone: four rows, each name drawn, no step lit, the rack's ground after them.
# 1e. The empty document's shot (1b): right of the silent Sampler row's steps, its dim hint
#    "Drag a sound here, or double-click one in the Library".
# 5b. "+ Instrument…" opened at start (--open-adder) over tests/fixtures/p7_catalogue.json and
#    the four test sets of tests/fixtures/instruments copied into the data folder: its rows as
#    text (the sets, the starter kit's twelve drums, the plugins and the failed file, each
#    under its section's title, then "Sample file…"), and in the shot the sets' title on the
#    list's ground over two set rows in the two row tones.
# 2b. p3_roll with the piano roll alone and the hint bar on (--hints on; a scripted run hides
#    it otherwise): the bar fills the window's last 22 px in the panels' ground, the roll's
#    velocity lane ending where it starts.
# 2c. p3_roll with the rack, the playlist, the piano roll and the mixer at 1000x560, too short
#    for every panel's least height: the roll gives way to five grid rows, the others show at
#    their least and the stack scrolls; the roll's grid and lane where
#    crates/app/src/ui/panels.rs stacks it.
# 2j. p3_roll with the playlist and the roll at the stack's foot at 1000x418 with the hint bar
#    on, the roll given way to its least: its whole velocity lane, a stem's middle and foot
#    included, above the hint bar, and the stack not scrolling.
# 1f. The instrument window opened at start (--open-instrument channel:1), a window of its own,
#    shot alone (--screenshot-window instrument): on the test set "Round robin" (a drum: one
#    pad) and the starter document's Kick 909 (a kit drum: one pad), and on the test set
#    "Layers" (a keyboard from key 36 with its roots dotted). Each twice, with the renderer the
#    toolkit picks and with the software renderer forced.
# 1i. The MIDI OUT group of an input channel's instrument window (p19_echo's "Synth", its MIDI
#    out set, --midi-out-ports standing in for the system's), shot beside a main window of
#    1000 px and of 1920 px, the instrument window seeded 560x560 and 960x560 (its own size,
#    tall enough for the group): the group's accent rule under the input's rows, the Port
#    picker filling its row to the padding, the Channel picker after the labels' column, Echo
#    and Close at the right edge above the foot line (positions from
#    crates/app/src/ui/instrument_window.rs).
# 1j. Dawsome Synth's instrument window on p33_sine, opened at start and shot alone: its first
#    size (924x516), its eight headings and the Presets as raised modules where
#    crates/app/src/ui/synth_panel.rs places them as a booth (two decks and the mixer between),
#    the chassis between them, a choice's raised key and the strip's LEVEL module under the left
#    deck (crates/app/src/probe/synth.rs).
# 2. p3_roll with the piano roll alone: probes notes, ghosts, rows, the bar line, the dimmed
#    rows and lines past the end, the key column's black and white keys, the ruler's beat tick,
#    the velocity stems and the C5 label (positions from crates/app/src/ui/piano_layout.rs,
#    colors as gen_p3_expected.py prints them); and the scroll bar under the grid, its thumb the
#    view's share at the start. The shot's layout dumped (--dump-layout) and checked by
#    tests/scripts/layout_bounds.py.
# 2s. p3_roll with the Library and the piano roll at 1000x560, the roll docked at 700 px, with
#    no scale and with --roll-scale minor-pentatonic: each layout dumped and checked by
#    tests/scripts/layout_bounds.py, and the strip's groups where its constants and its fold
#    law put them, the Len readout folded, and with the scale Preview and Follow as glyphs too
#    (crates/app/src/probe/roll_strip.rs).
# 2t. p3_roll's piano roll popped out (--pop-out piano-roll) in its own window at that window's
#    least width, 608 px (its place kept 608 wide in a settings file read and not written), shot
#    alone, with no scale and with --roll-scale minor-pentatonic, then a copy of p3_roll with its
#    channel renamed "Bass 808 low" (written beside the shots, impulse.wav with it) with the
#    scale: each layout dumped and checked by tests/scripts/layout_bounds.py (no text cut short
#    but the name the strip cuts itself: Notes and Loop whole), and the strip folded by its law,
#    the long name cut to "Bas…", every control inside the window
#    (crates/app/src/probe/roll_strip.rs).
# 2r. rp_keys_drums with the rack and the piano roll, the roll's player playing (--play-roll,
#    no device): the toolbar's Pat and Song both unlit, the roll's Stop lit, and the playhead in
#    the roll's grid and on the rack's steps at one tick, mid-pass; its layout dump checked by
#    tests/scripts/layout_bounds.py (crates/app/src/probe/roll_strip.rs).
# 2k. p33_chord (a chord at tick 0) with the piano roll alone at 64 px a step (its settings
#    file's zoom): the chord's stems in one column at the lane's left, tick 0's x + 2, and the
#    lane's ground beside them (crates/app/src/probe/fixes.rs).
# 2d. The same with --scroll end: the grid past the pattern's end, a bar line where the scroll
#    puts it, the thumb at the bar's end (crates/app/src/ui/scroll.rs).
# 2e. p3_roll with the rack alone and a Library sound held over channel 2's header
#    (--drag-over channel:2): the header's accent outline, none on channel 1's (positions from
#    crates/app/src/ui/layout.rs).
# 2f. p5_gain (five rows) with the rack and the playlist at 1000x560 and the last row's menu
#    open (--channel-menu channel:5): every row of the menu whole, the lower ones over the
#    playlist (positions from crates/app/src/ui/menu.rs and ui/panels.rs).
# 2g. p15_long_song (a song of 19 bars, a two-bar pattern) with --scroll end: the playlist
#    alone scrolled 4 bars past the song's end, the bar at its foot with the thumb at its end; the
#    rack alone with its steps scrolled to their end under the fixed name and knobs, the bar
#    under the rows (positions from crates/app/src/ui/playlist_layout.rs, ui/layout.rs and
#    ui/scroll.rs).
# 2h. p5_gain with the rack alone at 1000x400, the hint bar on and the last row's menu open: the
#    menu stays above the hint bar and under the rack's header (too tall to flip up there, it
#    sits as low as it fits), every row whole, no menu label over the bar; and p8_ui
#    with the playlist alone at 1000x260 and the curve menu open on its automation's handle
#    (--curve-menu automation:1): too short for the playlist's least height, the stack scrolls,
#    and the menu, which flipped up would leave the stack, sits as low as it fits at the tracks'
#    foot, on the hint bar's top, every row whole (positions from crates/app/src/ui/menu.rs,
#    ui/layout.rs, ui/panels.rs and ui/playlist_layout.rs).
# 2i. p5_gain with the mixer alone at 1000x480, the hint bar on and the add menu of insert 12's
#    add tile open (--slot-menu insert:12,slot:0): the menu, too tall to flip up, sits on the
#    hint bar's top, every row whole; and p10_library with the Library alone at
#    1000x866, the hint bar on and the menu of Port A's row, its last whole row, open
#    (--library-menu "device:Port A"): the menu flips up at the panel's foot, its row whole
#    (positions from crates/app/src/ui/menu.rs, ui/mixer_layout.rs, ui/browser.rs and the
#    Library's rows). Twice, with the renderer the toolkit picks and with the software renderer
#    forced.
# 3. p4_two_clips, p4_loop and p4_loop_off with the playlist alone: probes clips, lanes, bar
#    lines, bar numbers and the loop strip (positions from
#    crates/app/src/ui/playlist_layout.rs, colors as gen_p4_expected.py prints them); then
#    p4_two_clips with two changes of signature (--signature-change): the ruler's flags and
#    the lanes' bars of the meter map.
# 4. p5_gain and p5_delay_sync with the mixer alone: probes fader caps, strip bodies, the
#    selection outline, route buttons, meters, the delay's block (its name, its lit light) and
#    the add tile (positions from crates/app/src/ui/mixer_layout.rs, colors of the mixer's
#    palette); and that the name of strip 10, which runs under the effects area at 1000 px,
#    stops at the area's edge. Each run says which renderer drew it.
# 4b. The same mixer shots and probes with the software renderer forced (ICED_BACKEND=tiny-skia),
#    the one the toolkit falls back to without a usable GPU: it draws a clipped canvas frame's
#    text whole, so only names the mixer cuts itself stop at the effects area.
# 5. The plugin picker over tests/fixtures/p7_catalogue.json's instruments: its rows as text
#    (the order gen_p7_expected.py prints), three alternating row bands and the dimmer
#    failed file (positions from crates/app/src/ui/picker.rs). A scripted run reads the
#    catalogue only: it neither scans nor writes it. Then over tests/fixtures/p27_catalogue.json
#    (both formats): its rows as gen_p28_expected.py dumps them, and the format column naming
#    VST3 on the VST3 rows and CLAP on the plugin installed in both.
# 6. p8_ui at 1000x800 (the starter kit's twelve rows, Dawsome Synth's row and the plugins' four
#    hint lines above the tree: 44 px over the 700 it was, for the line where VST3 plugins go and
#    Dawsome Synth's row, then 56 px more for the Library's 24 px rows) with the Library (its
#    Samples tree on tests/fixtures/browser) and the playlist, its lanes kept at 32 px by a
#    settings file (a height chosen, as Alt+wheel keeps one): the Library's ground, search well
#    and tree rows, the saw clip's strip, waveform, body and center line, and the automation
#    clip's strip, body and line (positions from
#    crates/app/src/ui/browser.rs, the Library's rows and playlist_layout.rs, colors of the
#    Library's and the clips' palette).
# 6b. p8_notice with no audio device: two missing samples with long names and the audio being
#    off make notices far longer than the toolbar has room for; they stay on one line, cut
#    with an ellipsis (the probe looks for the notices' color above and below the line).
# 6c. p8_notice with no audio device at 1000, 960, 930, 900 and 880 px: Retry and File are
#    whole where the toolbar places them (positions from crates/app/src/ui/toolbar.rs), and a
#    notice, whole or cut with an ellipsis, shows left of Retry.
# 6d. The same p8_notice shots: Edit is whole between Retry and File (positions from
#    crates/app/src/ui/toolbar.rs); and F1 with the Edit menu shown at start (--show edit-menu):
#    the menu's box under the toolbar, its right edge under Edit's.
# 7. p7_sine with no audio device (PipeWire and ALSA pointed at nothing): the stream cannot
#    open, its player is parked rather than dropped, and the scripted --open-plugin still finds
#    the test sine and opens its parameter window. The run lasts past the first retry of the
#    device (at 5 s), which fails again and parks the player again, and still exits 0. The
#    catalogue is scanned into the output dir.
# 8. The Settings window opened at start (--panels settings), shot alone (--screenshot-window
#    settings; positions from crates/app/src/ui/settings_layout.rs, colors of the page's
#    palette): with --midi-ports none, the "MIDI input" title is bright, the line saying no
#    port was found is dim and no checkbox is ticked; with "Port A,Port B" and a settings file
#    playing both, their checkboxes are ticked; with a settings file choosing an output the
#    machine does not list (shown last, missing), "System default" is unchosen, its mark all the
#    unticked checkbox's tone, and the chosen mark's dot is the accent. No MIDI port is ever
#    opened. The window is 720 x
#    560 (--window-size, which a scripted run's Settings window takes over its share of the
#    main window's), where the General page stands in one column (two from 800 px, three from
#    1200).
# 8c. The Settings window 720 x 900 (--window-size: a scripted run's Settings window takes it
#    over its share of the main window's; a settings file, read and not written),
#    its General page whole: "Reset to defaults" its last thing, at the left margin, 132 x 18,
#    its words bright, the page's ground under it.
# 8d. The Settings window 1400 x 700 (--window-size; a settings file, read and not
#    written), with the two ports: its General page in three columns, each headed by its first
#    section's title in bright text, nothing drawn in the 32 px between two columns; its layout
#    dumped and checked (tests/scripts/layout_bounds.py).
# 8b. The Settings window at its least size, 420 x 240 (--window-size; a settings file, read
#    and not written), with the two ports playing: its three tabs, the first group's boxes,
#    the foot line and a scroller down its right edge (the page is longer than the window).
# 9. p9_stretch_ui with the playlist alone: right of the file's name, track 1's stretched clip
#    names its stretch in the title strip and track 2's unstretched clip holds nothing. The
#    stretch is kept in a cache dir under the output dir.
# 10. The Library alone (positions from crates/app/src/ui/browser.rs and the Library's rows,
#    crates/app/src/ui/library.rs; colors of its palette): p10_library at 1000x908, so all its
#    rows show, with tests/fixtures/p7_catalogue.json and two MIDI ports given, a settings file
#    playing Port A: the section headers at their rows with their counts, Port A's lit tick and
#    "→ kick", Port B's unlit tick, Port C dim as unplugged; then at 1000x860 a new document
#    with nothing installed and no port: the empty states, dim, and the Rescan button. Each
#    shot twice, with the renderer the toolkit picks and with the software renderer forced. No
#    MIDI port is ever opened, and the settings file is read, not written.
# 11. The Library alone at 1000x908 (every section header shows) with the four test sets of
#    tests/fixtures/instruments copied into the data folder's instruments/ (positions from
#    crates/app/src/ui/browser.rs and the Library's rows): the Instruments header counts the
#    kit and the sets, "Instrument sets" is written dim, and each set's row holds its glyph and
#    its name. Twice, with the renderer the toolkit picks and with the software renderer forced.
# 12. The same Library with the set "Pad" previewed (--library-preview, as a click on its row):
#    Pad's row ends in the "playing" mark in the accent and the other sets' rows have none
#    (positions from crates/app/src/ui/browser.rs and the Library's rows). Twice, with the
#    renderer the toolkit picks and with the software renderer forced.
# 13. The Settings window on its Keys page at 720x560 (--window-size, --settings-page keys,
#    --screenshot-window settings; positions from crates/app/src/ui/keys_page.rs): the piano
#    row chosen, the drawn keys' faces (a white
#    and a black note, a control, a key that plays nothing, a key keeping its shortcut). Twice,
#    with the renderer the toolkit picks and with the software renderer forced.
# 14. F1 with the rack and the first-run note shown (--callouts on; a scripted run hides it
#    otherwise): the ring around the toolbar's keyboard switch, the arrow and the bubble's
#    border and ground (positions from crates/app/src/ui/callout.rs and ui/toolbar.rs). Twice,
#    as 13.
# 15. k6_forty_tracks with the Library, the rack and the playlist in a window as large as
#    1920x1080 (fitted to its monitor), the hint bar on: the playlist takes the height the rack
#    leaves, its lanes running down to its scroll bar on the hint bar (crates/app/src/ui/panels.rs,
#    ui/playlist_layout.rs).
# 16. The Help window opened at start (--show help), shot alone (--screenshot-window help) at
#    its first size: the contents on the panels' ground with the first entry lit, the page on
#    the well's ground, the foot line, and the first section's picture drawn on the page, read
#    from assets/help as a run from the build folder finds it (positions from
#    crates/app/src/ui/help_window.rs).
# 16b. The Jam on p36_band (Drums, Bass, Keys, Lead): its prompt over the main window (--show
#    jam), the Jam window opened from it (--show jam-window, shot alone with --screenshot-window
#    jam, at its fixed 600 x 560: its settings in two columns, the dice, the channel table and the
#    buttons) and Settings' Music page with p36_keyed's key (D dorian,
#    --settings-page music): each layout dumped and checked by tests/scripts/layout_bounds.py
#    (no text cut short, no text over text, nothing outside the window but what scrolls). No
#    pixel is probed: the shots are kept to look at.
# 16c. The Meters window on F1 (--panels meters, shot alone with --screenshot-window meters) at
#    its first size, 720 x 480, stopped with no audio device (--null-output: a thread calls the
#    player in real time, which hands out silence): the spectrum's panel, both peak meters and
#    the loudness bar on the meters' ground, the clip marks unlit, each readout's glass with its
#    words and its "—", the spectrum's grid lines and its curves along the plot's foot
#    (crates/app/src/probe/meters.rs, positions from crates/app/src/ui/meters_layout.rs); its
#    layout dumped and checked by tests/scripts/layout_bounds.py, in Graphite and then in each
#    other theme, the same byte for byte. Then F1 played (--play) into the same window: the
#    spectrum's curve in the accent and its grey hold line over the floor.
# 17. VST3 plugin windows (crates/host-vst3/tests/windows.rs, known answers gen_p29_expected.py):
#    the test module's View class opens its editor embedded in a window of ours, resizes it
#    from inside its own call, is held by its constraint when the window is resized, is
#    served by its frame's run loop, hears our focus as XEmbed's messages, closes on every
#    way out and twenty times over leaves nothing, and is offered a key our window hears first
#    (onKeyDown, onKeyUp), which then goes on to the app (W11); then the real plugins' editors
#    (crates/host-vst3/tests/real_windows.rs: Surge XT's VST3, Dexed, JS80P, DPF's 3-Band EQ, LSP's
#    Limiter Stereo, each skipped with a line when absent) open embedded, map inside ours within
#    2 s, three times over, and the host goes with one open; and the app (W10) opens the View's
#    editor from --open-plugin (p29_vst3_view.json: "opened Channel(ChannelId(1)): Embedded") and
#    quits with it open, the sine's project its parameter window ("... Generic"). Each test alone,
#    one window at a time, with a temp HOME, and no window of the class dawsome-test may be left
#    open after it.
# 17b. CLAP plugin windows (crates/host-clap/tests/windows.rs, known answers gen_p29_expected.py's
#    "clap" key): the GUI file's test interface opens embedded in a window of ours and closes by
#    its button (C1), its own request_resize resizes our window, a fixed one's hints following
#    (C2), a user's resize as the window manager tells it is held by its adjust_size and our
#    window follows (C3), and a resize asked of the window manager from another client (what
#    `xdotool windowsize` asks) ends where the interface holds it (C4); then Surge XT's CLAP, when
#    fetched (crates/host-clap/tests/real_windows.rs: the fetched copy, a temp HOME), dragged
#    wider and taller that way, our window ending each time at the size of Surge's own window
#    inside it, and what of the keys reaches ours (JUCE's window takes them: a key sent from it
#    stays Surge's, one sent to our window is ours; and on a nested X server the test starts,
#    Xvfb or Xephyr, keys typed with Surge's window focused reach ours by their raw events while
#    Surge's window still has them, Ctrl+A giving releases alone; skipped with a line without a
#    nested server: keys are never typed on the desktop's display). Each alone, as 17. Then the
#    typing keyboard through the app (crates/app/tests/plugin_window_keys.rs): the GUI file's
#    interface opened from --open-plugin, keys sent to our window around it as the X server
#    sends them, the notes the player starts and ends (--key-monitor) those the piano row's
#    table gives (A 60, S 62, D 64), none for Ctrl+A, Esc, or with the keyboard off; a key from
#    the interface's own window, which takes none, reaches ours; and on a nested X server, keys
#    typed with the interface's window focused play once, by their key event and raw event
#    both, then by the raw event alone (the test hearing the interface's keys, as JUCE does),
#    none for Ctrl+A, Esc or with the keyboard off (skipped likewise).
# 18. The parameter window, shot alone (--screenshot-window params) at its first
#    size: p27_vst3_fx's VST3 test gain, which has no editor, opened by --open-plugin effect:1;
#    its list written out (--dump-params) is its title, "<insert> slot <n> — <plugin>" from the
#    fixture, over gen_p28's gain rows, and the shot heads the list with the place and draws the
#    rows: Gain filled to its middle, Steps to its end, Steps heard dim and empty (positions from
#    crates/app/src/ui/param_window.rs). Then, when Surge XT's VST3 is fetched, its 775 rows from
#    --open-params channel:1 with --scroll end, a temp HOME: the list's last rows are built at its
#    foot, the scroller's thumb there.
# 18b. The parameter window's Presets page (tests/scripts/presets_page.sh): on the test plugin's
#    presets copy with p47_sine.json, Basses/Low loaded and marked, "mess" and "zzz" filtered and
#    Later loaded while stopped, each page dump (--dump-presets) the one gen_p47_expected.py
#    writes; the marked page's layout checked by layout_bounds.py at its first size, its least
#    (420 x 240) and 200 %, and the same byte for byte in Slate; a plugin with no presets says
#    so; Surge XT's list with Leads/µcomputer marked, and filtered, when it is fetched.
# 19. A file dropped on the app's window from another X11 client (crates/app/tests/desktop_drop.rs:
#    the app on the X display, XWayland on a Wayland desktop, the test the XDND source, the pointer
#    never moved): the pointer the app asks of the X server when the drop comes is the one the X
#    server gives the test for that window, and no window of the class dawsome-test is left open.
# 20. The sample editor opened at start (--open-sample-editor channel:1), shot alone
#    (--screenshot-window sample-editor) at its first size: p30_fades_stereo's sampler (gen_p30's
#    stereo pair faded in and out) with frames 2..6 selected (--sample-editor-select 2-6): two
#    lanes under the ruler with the wells' gap between them, the frames' dots where gen_p30 puts
#    their values, the selection's shade and its accent edges, and the foot line (positions from
#    crates/app/src/ui/sample_editor.rs and ui/sample_view.rs). Twice, with the renderer the
#    toolkit picks and with the software renderer forced.
# 20c. The sample editor after Find hits (p42_drums_50 and _90: two slice markers placed by hand,
#    the found ones hollow and dimmer, probe::sample_editor's e3) and at its least size, its
#    rows broken only between their groups, its layout checked: nothing cut.
# 20b. The sample editor with six slice markers (p41_at_markers_plain, --open-sample-editor
#    channel:1) in each theme: each layout dumped and checked by layout_bounds.py and the same
#    byte for byte as Graphite's; in Graphite each marker's handle (a disc in the accent on the
#    ground's ring) and its dashed line probed (crates/app/src/probe/sample_editor.rs); then at
#    the window's least size (--sample-editor-size 560x320) its layout checked, nothing cut.
# 21. The zoom: F1 with the Library, the rack and the playlist at 100, 125, 150 and 200 %, 1920
#    x 1080 device pixels each, with the software renderer; each shot's layout dumped
#    (--dump-layout) and checked by tests/scripts/layout_bounds.py: the zoom asked, no text cut
#    short, no text over text, nothing outside the window but what scrolls. No pixel is pinned
#    at these zooms.
# 22. p4_two_clips with the Library, the playlist and the piano roll at 1000x600, the roll kept
#    taller than the area (its settings file's "piano_roll" height, as a divider dragged as far
#    up as it goes leaves it): the playlist at its least shows three rows of tracks whole and
#    the well under them where a fourth was cut, and down the Library's right edge its seam
#    (positions from crates/app/src/ui/playlist_layout.rs and ui/grip.rs).
# 23. The themes: 21's 100 % shot again in each theme but Graphite (--theme: Slate, Gilt, Garnet,
#    Fjord), each layout dumped, checked as 21's are and the same as 21's at 100 % byte for byte
#    (a theme moves nothing), and five of the theme's colours probed (the panel, a raised title
#    row, the playlist's 4-bar line, the toolbar's text, the accent on a lit button;
#    crates/app/src/probe/theme.rs). Then the synth window in Gilt, kept to look at.
# 24. An accent of the user's own: 21's 100 % shot again with --accent #3FA7D6 (the probe blue
#    of tests/fixtures/gen_accent_expected.py), its layout dump the same as 21's at 100 % byte
#    for byte (an accent moves nothing), the rack's lit button in the blue and Record in its own
#    colour; then the Settings window on its Theme page with that accent (--settings-page
#    theme), its swatch the blue, the wheel's hue dot at the blue's hue, and each theme's key
#    keeping its set's own panel and accent in its swatch (crates/app/src/probe/accent.rs).
#    Then p3_roll's piano roll with --note-color #E8F04A (the generator's notes' yellow-green):
#    the lead's notes and stems in it, the kick's ghosts in their own blue. No run writes its
#    colour.
# 25. "4K", last, where a 3840 x 2160 monitor is (xrandr --listmonitors; skipped with a line
#    where none is, as on one-screen machines and CI): F1 with every panel open on that monitor,
#    on X11 (DAWSOME_WINDOW_SYSTEM=x11), at --window-position its offset and --window-size its
#    size, both in the desktop's logical pixels, the desktop's scale read from a first run's
#    layout dump (X11 has one scale for every monitor); its layout dumped and checked by
#    tests/scripts/layout_bounds.py (nothing cut, nothing outside the window). No pixel is
#    pinned (at a fractional scale a probed pixel is not stable across desktops); the shot is
#    kept to look at. Its windows carry the class dawsome-test-4k: a desktop rule that sends
#    dawsome-test windows to another screen would otherwise move them off that monitor.
# Before any stage, one F1 window played for 3 s with --stats: when it drew 1 frame or fewer the
# script stops at once, saying the test window is not being drawn (the screen the dawsome-test
# window rule sends it to covered by another window); without a frame count it warns and goes on.
# Every run gets per-user folders of its own under the output dir, so nothing reads or writes
# the user's settings, caches or data, and its window the application id dawsome-test
# (DAWSOME_APP_ID), so a window rule of the desktop can tell it from the app's. Every run whose
# shot is probed passes --theme graphite but the themes' own (23, Gilt's synth window): the
# probes' colours are Graphite's, and the default theme is Slate (the Help
# window's pictures, scripts/help-shots.sh, show the default, as a new user sees the app).
# Usage: scripts/ui-check.sh [output-dir]   (default: <target dir>/ui-check)
set -euo pipefail
cd -- "$(dirname -- "$(realpath -- "${BASH_SOURCE[0]}")")/.."
target_dir="$(scripts/target-dir.sh)"
out_dir="${1:-$target_dir/ui-check}"
mkdir -p -- "$out_dir"
export XDG_CONFIG_HOME="$out_dir/xdg/config" XDG_CACHE_HOME="$out_dir/xdg/cache" \
    XDG_DATA_HOME="$out_dir/xdg/data" XDG_STATE_HOME="$out_dir/xdg/state"
export DAWSOME_APP_ID=dawsome-test
rm -rf -- "$XDG_CONFIG_HOME"
mkdir -p -- "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME" "$XDG_DATA_HOME" "$XDG_STATE_HOME"

# First, whether a test window is drawn at all: F1 playing for 3 s (its playhead asks for about
# 30 frames a second) and the frames the app's --stats counts. Why: a window on a screen
# another window covers still gets its updates but the desktop draws it about once (2026-12-01:
# "108 updates (35.1/s), 1 frames drawn (0.3/s) in 3.1 s"; the same run under X11 drew 91),
# and every later stage then timed out or probed a stale picture with no word of why.
stats="$(cargo run -q -p dawsome-app -- --theme graphite \
    --load tests/fixtures/f1_four_on_floor.json --window-size 640x400 --null-output --play \
    --quit-after 3000 --stats)"
frames="$(printf '%s\n' "$stats" | sed -n 's/^window: .*, \([0-9][0-9]*\) frames drawn .*/\1/p')"
if [ -z "$frames" ]; then
    echo "ui-check: warning: the app's --stats gave no frame count; not checked whether the test window is drawn" >&2
elif [ "$frames" -le 1 ]; then
    echo "ui-check: the test window is not being drawn (is the screen the dawsome-test window rule sends it to covered by another window?)" >&2
    exit 1
fi

shot="$out_dir/f1.png"
rm -f -- "$shot"
cargo run -q -p dawsome-app -- --theme graphite --load tests/fixtures/f1_four_on_floor.json \
    --screenshot "$shot" --screenshot-after 800 --quit-after 4000
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::tests::f1_screenshot_lights_steps_1_5_9_13 --nocapture
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::fixes::t1_every_toolbar_group_fills_its_cell --nocapture
# At 1000 px the panel buttons fold (they show from 1049.292 px with the time signature beside
# the tempo): their probes take F1 at 1080 px.
shot="$out_dir/f1_1080.png"
rm -f -- "$shot"
# No device (--null-output): the probes' spread has no notices, and an output at another rate
# than the project's puts one up (its resampling note), which folds the panel buttons here.
cargo run -q -p dawsome-app -- --theme graphite --load tests/fixtures/f1_four_on_floor.json \
    --window-size 1080x560 --null-output --screenshot "$shot" --screenshot-after 800 \
    --quit-after 4000
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::ease::a1_the_open_panels_button_is_lit_and_the_others_are_not --nocapture
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::fixes::t3_the_panel_icons_keep_their_size --nocapture

# p39_quantize with its clip selected: a tick in the accent at the top of its body for each of
# the five hits it plays clear of its fade handles (the first two lie under the fade in's), and
# each handle's disc in the accent (probe/warp.rs). They are drawn wholly inside the body, not into a
# clipped frame, whose contents the GPU renderer dropped on the tracks.
shot="$out_dir/w1_transients.png"
rm -f -- "$shot"
cargo run -q -p dawsome-app -- --theme graphite --load tests/fixtures/p39_quantize.json \
    --panels playlist --window-size 1000x400 --null-output --select-clip clip:1 \
    --screenshot "$shot" --screenshot-after 2000 --quit-after 5000
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::warp::w1_a_selected_clip_marks_its_hits --nocapture

# The clip strip's tempo at the main window's least width (960 x 540 at 200 %, the software
# renderer): gen_p44's loop read sure ("128.0 BPM · 2 bars"), its 1% long twin unsure and ten
# seconds of silence with none, the strip opened as a double-click does (--clip-properties), in
# Graphite and Slate. Each layout dump checked by layout_bounds.py: the open strip makes the
# header scroll sideways rather than cut a control. The pictures are kept to look at.
for case in loop long none; do
    for theme in graphite slate; do
        shot="$out_dir/t_tempo_${case}_$theme.png"
        dump="$out_dir/t_tempo_${case}_$theme.json"
        rm -f -- "$shot" "$dump"
        ICED_BACKEND=tiny-skia cargo run -q -p dawsome-app -- --theme "$theme" \
            --load "tests/fixtures/p44_clip_$case.json" --panels browser,rack,playlist \
            --window-size 960x540 --zoom 200 --null-output --clip-properties clip:1 \
            --screenshot "$shot" --screenshot-after 2500 --quit-after 6000 --dump-layout "$dump"
        scripts/python.sh -I -B tests/scripts/layout_bounds.py "$dump"
    done
done

# p38_both's clip moved to ticks 192..960 at full gain, fading in over 48000 frames and out over
# 36000 (written beside the shots), selected and at rest: selected, a disc in the accent hangs
# at each fade's inner end; at rest (nothing selected, no pointer over it) no accent at all; in
# both the body above each fade's line is shaded (probe/fades.rs).
faded="$out_dir/p38_faded_wide.json"
scripts/python.sh -I -c 'import json, os, sys
project = json.load(open(sys.argv[1]))
project["channels"][0]["sample"] = os.path.abspath("tests/fixtures/p38_sound/flat.wav")
project["playlist"]["clips"][0].update(
    start=192, length=768, gain=1.0, fade_in=48000, fade_out=36000)
json.dump(project, open(sys.argv[2], "w"))' tests/fixtures/p38_both.json "$faded"
for state in selected rest; do
    selected=()
    if [ "$state" = selected ]; then
        selected=(--select-clip clip:1)
        probe=h1_a_selected_faded_clip_shows_its_handles_and_shades_its_fades
    else
        probe=h2_a_faded_clip_at_rest_shows_no_handles_and_keeps_its_shade
    fi
    shot="$out_dir/h_faded_$state.png"
    rm -f -- "$shot"
    cargo run -q -p dawsome-app -- --theme graphite --load "$faded" --panels playlist \
        --window-size 1000x400 --null-output "${selected[@]}" \
        --screenshot "$shot" --screenshot-after 2000 --quit-after 5000
    DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
        "probe::fades::$probe" --nocapture
done

# F1 in 6/8 (--time-signature, which grows its bar to two of 288 ticks): the rack's 24 steps
# in groups of two, a beat line between groups (probe::tests, gen_p34_expected.py's step grid),
# and the toolbar's time signature reading "6/8" right of the tempo in its layout dump.
shot="$out_dir/f1_6_8.png"
dump="$out_dir/f1_6_8.json"
rm -f -- "$shot" "$dump"
cargo run -q -p dawsome-app -- --theme graphite --load tests/fixtures/f1_four_on_floor.json \
    --time-signature 6/8 --panels rack --window-size 1200x560 --screenshot "$shot" \
    --screenshot-after 800 --quit-after 4000 --dump-layout "$dump"
scripts/python.sh -I -B tests/scripts/layout_bounds.py "$dump"
scripts/python.sh -I tests/scripts/signature_readout.py "$dump" 6/8
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::tests::f1_in_6_8_draws_two_bars_of_twelve_steps_in_groups_of_two --nocapture

shot="$out_dir/t1_toolbar_1920.png"
rm -f -- "$shot"
cargo run -q -p dawsome-app -- --theme graphite \
    --panels browser,rack,playlist --window-size 1920x600 \
    --screenshot "$shot" --screenshot-after 800 --quit-after 4000
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::fixes::t1_every_toolbar_group_fills_its_cell --nocapture
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::fixes::t3_the_panel_icons_keep_their_size --nocapture

offscreen="$out_dir/toolbar-offscreen"
rm -rf -- "$offscreen"
mkdir -p -- "$offscreen"
DAWSOME_UI_OUT="$offscreen" DAWSOME_UI_WIDTHS=2560 cargo test -q -p dawsome-app -- --ignored \
    --exact app::tests::toolbar_shots --nocapture
shot="$offscreen/toolbar_2560.png"
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::fixes::t1_every_toolbar_group_fills_its_cell --nocapture
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::fixes::t3_the_panel_icons_keep_their_size --nocapture

shot="$out_dir/a1_first_start_panels.png"
dump="$out_dir/a1_first_start_panels.json"
rm -f -- "$shot" "$dump"
# No device, as the 1080 px shot above: the probe's spread has no notices.
cargo run -q -p dawsome-app -- --theme graphite \
    --panels browser,rack,playlist,mixer --window-size 1080x560 --null-output \
    --screenshot "$shot" --screenshot-after 800 --quit-after 4000 --dump-layout "$dump"
scripts/python.sh -I -B tests/scripts/layout_bounds.py "$dump"
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::ease::a1_the_first_start_panels_buttons_are_lit --nocapture

shot="$out_dir/new.png"
rm -f -- "$shot"
cargo run -q -p dawsome-app -- --theme graphite \
    --screenshot "$shot" --screenshot-after 800 --quit-after 4000
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::tests::new_document_screenshot_shows_the_rack_header_and_an_unlit_sampler_row \
    --nocapture
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::ease::a2_an_empty_sampler_row_shows_its_hint_right_of_its_steps --nocapture

starter_data="$out_dir/xdg/data-starter"
rm -rf -- "$starter_data"
mkdir -p -- "$starter_data/dawsome/starter-kit"
cp assets/sounds/*.wav "$starter_data/dawsome/starter-kit/"
shot="$out_dir/a6_starter.png"
rm -f -- "$shot"
XDG_DATA_HOME="$starter_data" cargo run -q -p dawsome-app -- --theme graphite \
    --load tests/fixtures/a6_starter.json --window-size 1000x560 \
    --screenshot "$shot" --screenshot-after 800 --quit-after 4000
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::ease::a6_the_starter_document_shows_four_kit_rows_with_no_step_lit --nocapture

for backend in picked tiny-skia; do
    forced=()
    suffix=
    if [ "$backend" = tiny-skia ]; then
        forced=(ICED_BACKEND=tiny-skia)
        suffix=_software
    fi
    for case in "p11_rr a4_a_drum_set_shows_pads" \
        "a6_starter a4_a_kit_sound_shows_a_pad" \
        "p11_layers a4_a_pitched_set_shows_a_keyboard_with_its_roots"; do
        fixture="${case%% *}"
        probe="${case##* }"
        shot="$out_dir/a4_$fixture$suffix.png"
        rm -f -- "$shot"
        renderer="$(env "${forced[@]}" XDG_DATA_HOME="$starter_data" cargo run -q -p dawsome-app -- --theme graphite \
            \
            --load "tests/fixtures/$fixture.json" --window-size 1000x700 \
            --open-instrument channel:1 --screenshot "$shot" --screenshot-window instrument \
            --screenshot-after 1200 --quit-after 4500 --stats | sed -n 's/^renderer: //p')"
        echo "ui-check: the instrument window on $fixture drew with ${renderer:-no renderer}"
        if [ "$backend" = tiny-skia ] && [ "$renderer" != tiny-skia ]; then
            echo "ui-check: the forced software run of $fixture drew with '$renderer'" >&2
            exit 1
        fi
        DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
            "probe::ease::$probe" --nocapture
    done
done

for case in "1000 560" "1920 960"; do
    main="${case%% *}"
    instrument="${case##* }"
    shot="$out_dir/m1_midi_out_$main.png"
    rm -f -- "$shot"
    midi_out_config="$out_dir/xdg/config-midi-out-$instrument"
    rm -rf -- "$midi_out_config"
    mkdir -p -- "$midi_out_config/dawsome"
    printf '{"instrument_window":{"width":%s.0,"height":560.0}}\n' "$instrument" \
        > "$midi_out_config/dawsome/settings.json"
    XDG_CONFIG_HOME="$midi_out_config" cargo run -q -p dawsome-app -- --theme graphite \
        --load tests/fixtures/p19_echo.json --window-size "${main}x700" \
        --midi-out-ports "Synth:Synth MIDI 1 24:0,Midi Through:Midi Through Port-0 14:0" \
        --open-instrument channel:1 --screenshot "$shot" --screenshot-window instrument \
        --screenshot-after 1200 --quit-after 4500
    DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
        probe::midi_out::m1_the_midi_out_group_lines_up_under_the_input --nocapture
done

shot="$out_dir/s4_synth_window.png"
rm -f -- "$shot"
cargo run -q -p dawsome-app -- --theme graphite \
    --load tests/fixtures/p33_sine.json --window-size 1000x700 \
    --open-instrument channel:1 --screenshot "$shot" --screenshot-window instrument \
    --screenshot-after 1200 --quit-after 4500
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::synth::s4_the_synth_window_shows_its_headings_as_blocks --nocapture

roll="$out_dir/p3.png"
dump="$out_dir/p3.json"
rm -f -- "$roll" "$dump"
cargo run -q -p dawsome-app -- --theme graphite \
    --load tests/fixtures/p3_roll.json --panels piano-roll \
    --window-size 1000x560 --screenshot "$roll" --screenshot-after 800 --quit-after 4000 \
    --dump-layout "$dump"
DAWSOME_UI_SHOT="$roll" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::tests::p3_screenshot_shows_the_piano_roll --nocapture
scripts/python.sh -I -B tests/scripts/layout_bounds.py "$dump"

# The piano roll's Chord window (--chord-window) on p46_chord_shot (C major, single notes, the
# whole channel acted on): its layout dumped in Slate and Graphite, checked by layout_bounds.py,
# the same byte for byte in both, holding the window's title and its line ("3 chords."); the
# pictures kept to look at (the in-key triads previewed, the notes as they were faint).
for theme in slate graphite; do
    shot="$out_dir/p46_chord_$theme.png"
    dump="$out_dir/p46_chord_$theme.json"
    rm -f -- "$shot" "$dump"
    cargo run -q -p dawsome-app -- --theme "$theme" \
        --load tests/fixtures/p46_chord_shot.json --panels piano-roll --chord-window \
        --window-size 1000x560 --screenshot "$shot" --screenshot-after 900 --quit-after 4000 \
        --dump-layout "$dump"
    scripts/python.sh -I -B tests/scripts/layout_bounds.py "$dump"
    for words in '"Chord"' '"3 chords."' '"Apply"'; do
        if [ "$(grep -c -F -- "$words" "$dump")" -eq 0 ]; then
            echo "ui-check: the Chord window's dump lacks $words" >&2
            exit 1
        fi
    done
done
if ! cmp -s -- "$out_dir/p46_chord_slate.json" "$out_dir/p46_chord_graphite.json"; then
    echo "ui-check: the Chord window's layout differs between Slate and Graphite" >&2
    exit 1
fi

# The helper windows beside the roll: the Arpeggiate window (--arpeggiate-window) on
# p46_arp_shot (a C major chord a bar long, Up in sixteenths previewed), the Strum window
# (--strum-window) on p46_strum_shot (two chords, Low to high previewed) and the Chord window on
# p46_chord_shot, in Slate at 1000 x 560 (the window at the roll's right under its strip) and in
# the roll's own window at its least, 608 x 224 (its place kept that size in a settings file read
# and not written; the window centred there): each layout dumped and checked by
# layout_bounds.py, holding the window's title, its line and Apply; the pictures kept to look at.
helper_config="$out_dir/xdg/config-roll-helpers"
rm -rf -- "$helper_config"
mkdir -p -- "$helper_config/dawsome"
printf '{"panel_windows":{"piano-roll":{"width":608.0,"height":224.0}}}\n' \
    > "$helper_config/dawsome/settings.json"
for helper in "arpeggiate p46_arp_shot Arpeggiate 1_chord" \
    "strum p46_strum_shot Strum 2_chords" \
    "chord p46_chord_shot Chord 3_chords."; do
    read -r flag project title line <<<"$helper"
    for size in main least; do
        shot="$out_dir/p46_${flag}_$size.png"
        dump="$out_dir/p46_${flag}_$size.json"
        rm -f -- "$shot" "$dump"
        if [ "$size" = main ]; then
            cargo run -q -p dawsome-app -- --theme slate --load "tests/fixtures/$project.json" \
                --panels piano-roll "--$flag-window" --window-size 1000x560 \
                --screenshot "$shot" --screenshot-after 900 --quit-after 4000 \
                --dump-layout "$dump"
        else
            XDG_CONFIG_HOME="$helper_config" cargo run -q -p dawsome-app -- --theme slate \
                --load "tests/fixtures/$project.json" --pop-out piano-roll "--$flag-window" \
                --screenshot "$shot" --screenshot-window piano-roll --screenshot-after 1500 \
                --quit-after 4000 --dump-layout "$dump"
        fi
        scripts/python.sh -I -B tests/scripts/layout_bounds.py "$dump"
        for words in "\"$title\"" "\"${line//_/ }\"" '"Apply"'; do
            if [ "$(grep -c -F -- "$words" "$dump")" -eq 0 ]; then
                echo "ui-check: the $title window's $size dump lacks $words" >&2
                exit 1
            fi
        done
    done
done

# The piano roll's notes menu (--notes-menu, under the strip's Notes button) on p46_chord_shot
# (C major, so the scale steps act), its 12 rows from Quantize… (Cut, Copy, Paste, Duplicate and
# Delete are the right press's menu's alone): at 1000 x 560 and in the roll's own window at its
# least, 608 x 224, where its rows scroll; each layout dumped and checked by layout_bounds.py,
# holding the first, the new and the last rows' words and not Cut; pictures kept.
for size in main least; do
    shot="$out_dir/p46_notes_menu_$size.png"
    dump="$out_dir/p46_notes_menu_$size.json"
    rm -f -- "$shot" "$dump"
    if [ "$size" = main ]; then
        cargo run -q -p dawsome-app -- --theme slate --load tests/fixtures/p46_chord_shot.json \
            --panels piano-roll --notes-menu --window-size 1000x560 \
            --screenshot "$shot" --screenshot-after 900 --quit-after 4000 --dump-layout "$dump"
    else
        XDG_CONFIG_HOME="$helper_config" cargo run -q -p dawsome-app -- --theme slate \
            --load tests/fixtures/p46_chord_shot.json --pop-out piano-roll --notes-menu \
            --screenshot "$shot" --screenshot-window piano-roll --screenshot-after 1500 \
            --quit-after 4000 --dump-layout "$dump"
    fi
    scripts/python.sh -I -B tests/scripts/layout_bounds.py "$dump"
    for words in '"Quantize…"' '"Up a scale step"' '"Down a scale step"' '"Humanize"'; do
        if [ "$(grep -c -F -- "$words" "$dump")" -eq 0 ]; then
            echo "ui-check: the notes menu's $size dump lacks $words" >&2
            exit 1
        fi
    done
    if [ "$(grep -c -F -- '"Cut"' "$dump")" -ne 0 ]; then
        echo "ui-check: the notes menu's $size dump holds Cut, the right press's alone" >&2
        exit 1
    fi
done

for case in "length" "scale minor-pentatonic"; do
    fold="${case%% *}"
    scale=()
    probe=probe::roll_strip::p3_the_rolls_strip_at_700_folds_its_length
    if [[ "$case" == *" "* ]]; then
        scale=(--roll-scale "${case##* }")
        probe=probe::roll_strip::p3_the_rolls_strip_at_700_with_a_scale_folds_preview_and_follow_too
    fi
    shot="$out_dir/p3_strip_700_$fold.png"
    dump="$out_dir/p3_strip_700_$fold.json"
    rm -f -- "$shot" "$dump"
    cargo run -q -p dawsome-app -- --theme graphite \
        --load tests/fixtures/p3_roll.json --panels browser,piano-roll \
        --browser-root tests/fixtures/browser "${scale[@]}" --window-size 1000x560 \
        --screenshot "$shot" --screenshot-after 800 --quit-after 4000 --dump-layout "$dump"
    scripts/python.sh -I -B tests/scripts/layout_bounds.py "$dump"
    DAWSOME_UI_DUMP="$dump" cargo test -q -p dawsome-app -- --ignored --exact "$probe" \
        --nocapture
done

roll_config="$out_dir/xdg/config-roll-least"
rm -rf -- "$roll_config"
mkdir -p -- "$roll_config/dawsome"
printf '{"panel_windows":{"piano-roll":{"width":608.0,"height":400.0}}}\n' \
    > "$roll_config/dawsome/settings.json"
renamed="$out_dir/p3_roll_bass_808_low.json"
scripts/python.sh -I -c 'import json, sys
project = json.load(open(sys.argv[1]))
project["channels"][0]["name"] = "Bass 808 low"
json.dump(project, open(sys.argv[2], "w"))' tests/fixtures/p3_roll.json "$renamed"
cp -- tests/fixtures/impulse.wav "$out_dir/impulse.wav"
for case in "length tests/fixtures/p3_roll.json" \
    "scale tests/fixtures/p3_roll.json minor-pentatonic" \
    "name $renamed minor-pentatonic"; do
    read -r fold project mode <<<"$case"
    scale=()
    if [ -n "${mode:-}" ]; then
        scale=(--roll-scale "$mode")
    fi
    case "$fold" in
        length) probe=p3_the_rolls_own_window_at_its_least_folds_its_length_and_switches ;;
        scale) probe=p3_the_rolls_own_window_at_its_least_with_a_scale_shows_every_control ;;
        name) probe=p3_the_rolls_own_window_at_its_least_cuts_a_long_name_to_fit ;;
    esac
    shot="$out_dir/p3_roll_window_least_$fold.png"
    dump="$out_dir/p3_roll_window_least_$fold.json"
    rm -f -- "$shot" "$dump"
    XDG_CONFIG_HOME="$roll_config" cargo run -q -p dawsome-app -- --theme graphite \
        --load "$project" --pop-out piano-roll "${scale[@]}" \
        --screenshot "$shot" --screenshot-window piano-roll --screenshot-after 1500 \
        --quit-after 4000 --dump-layout "$dump"
    scripts/python.sh -I -B tests/scripts/layout_bounds.py "$dump"
    DAWSOME_UI_DUMP="$dump" cargo test -q -p dawsome-app -- --ignored --exact \
        "probe::roll_strip::$probe" --nocapture
done

shot="$out_dir/rp_roll_playing.png"
dump="$out_dir/rp_roll_playing.json"
rm -f -- "$shot" "$dump"
cargo run -q -p dawsome-app -- --theme graphite \
    --load tests/fixtures/rp_keys_drums.json --panels rack,piano-roll \
    --window-size 1000x700 --null-output --midi-ports none --play-roll \
    --screenshot "$shot" --screenshot-after 1300 --quit-after 2500 --dump-layout "$dump"
scripts/python.sh -I -B tests/scripts/layout_bounds.py "$dump"
DAWSOME_UI_SHOT="$shot" DAWSOME_UI_DUMP="$dump" cargo test -q -p dawsome-app -- --ignored \
    --exact probe::roll_strip::rp_the_roll_player_shows_its_playhead_in_the_roll_and_the_rack_at_one_tick \
    --nocapture
DAWSOME_UI_SHOT="$roll" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::fixes::p2_the_rolls_bar_shows_the_view_at_its_start --nocapture

# The chord at the first tick at 64 px a step: its stems stand in one column at the lane's left.
roll="$out_dir/p2_chord_64.png"
chord_config="$out_dir/xdg/config-chord-64"
rm -rf -- "$roll" "$chord_config"
mkdir -p -- "$chord_config/dawsome"
printf '{"piano_roll":{"zoom":64.0}}\n' > "$chord_config/dawsome/settings.json"
XDG_CONFIG_HOME="$chord_config" cargo run -q -p dawsome-app -- --theme graphite \
    --load tests/fixtures/p33_chord.json --panels piano-roll --window-size 1000x560 \
    --screenshot "$roll" --screenshot-after 800 --quit-after 4000
DAWSOME_UI_SHOT="$roll" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::fixes::p2_a_chord_at_the_first_tick_stands_its_stems_at_the_lanes_left --nocapture

roll="$out_dir/p2_roll_end.png"
rm -f -- "$roll"
cargo run -q -p dawsome-app -- --theme graphite \
    --load tests/fixtures/p3_roll.json --panels piano-roll \
    --window-size 1000x560 --scroll end --screenshot "$roll" --screenshot-after 800 \
    --quit-after 4000
DAWSOME_UI_SHOT="$roll" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::fixes::p2_the_roll_scrolled_to_its_end --nocapture

shot="$out_dir/p4_drag_over.png"
rm -f -- "$shot"
cargo run -q -p dawsome-app -- --theme graphite --load tests/fixtures/p3_roll.json --panels rack \
    --window-size 1000x560 --drag-over channel:2 --screenshot "$shot" --screenshot-after 800 \
    --quit-after 4000
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::fixes::p4_a_held_sound_outlines_the_header_it_would_replace --nocapture

shot="$out_dir/p5_channel_menu.png"
rm -f -- "$shot"
cargo run -q -p dawsome-app -- --theme graphite \
    --load tests/fixtures/p5_gain.json --panels rack,playlist \
    --window-size 1000x560 --channel-menu channel:5 --screenshot "$shot" \
    --screenshot-after 800 --quit-after 4000
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::fixes::p5_the_last_rack_rows_menu_shows_whole_over_the_playlist --nocapture

shot="$out_dir/p5_menu_over_hint_bar.png"
rm -f -- "$shot"
cargo run -q -p dawsome-app -- --theme graphite --load tests/fixtures/p5_gain.json --panels rack \
    --window-size 1000x400 --hints on --channel-menu channel:5 --screenshot "$shot" \
    --screenshot-after 800 --quit-after 4000
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::fixes::p5_a_menu_stays_above_the_hint_bar --nocapture

shot="$out_dir/p5_curve_menu.png"
rm -f -- "$shot"
cargo run -q -p dawsome-app -- --theme graphite --load tests/fixtures/p8_ui.json --panels playlist \
    --window-size 1000x260 --hints on --curve-menu automation:1 --screenshot "$shot" \
    --screenshot-after 800 --quit-after 4000
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::fixes::p5_the_curve_menu_shows_whole_at_the_tracks_foot --nocapture

for backend in picked tiny-skia; do
    forced=()
    suffix=
    if [ "$backend" = tiny-skia ]; then
        forced=(ICED_BACKEND=tiny-skia)
        suffix=_software
    fi
    shot="$out_dir/p5_add_menu$suffix.png"
    rm -f -- "$shot"
    renderer="$(env "${forced[@]}" cargo run -q -p dawsome-app -- --theme graphite \
        --load tests/fixtures/p5_gain.json --panels mixer --window-size 1000x480 --hints on \
        --slot-menu insert:12,slot:0 --screenshot "$shot" --screenshot-after 800 \
        --quit-after 4000 --stats | sed -n 's/^renderer: //p')"
    echo "ui-check: the add menu drew with ${renderer:-no renderer}"
    if [ "$backend" = tiny-skia ] && [ "$renderer" != tiny-skia ]; then
        echo "ui-check: the forced software run of the add menu drew with '$renderer'" >&2
        exit 1
    fi
    DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
        probe::fixes::p5_the_add_menu_shows_whole_at_the_window_foot --nocapture

    shot="$out_dir/p5_library_row_menu$suffix.png"
    rm -f -- "$shot"
    renderer="$(env "${forced[@]}" cargo run -q -p dawsome-app -- --theme graphite \
        --load tests/fixtures/p10_library.json --panels browser \
        --browser-root tests/fixtures/browser --cache tests/fixtures/p7_catalogue.json \
        --midi-ports "Port A,Port B" --window-size 1000x866 --hints on \
        --library-menu "device:Port A" --screenshot "$shot" --screenshot-after 800 \
        --quit-after 4000 --stats | sed -n 's/^renderer: //p')"
    echo "ui-check: the Library row menu drew with ${renderer:-no renderer}"
    if [ "$backend" = tiny-skia ] && [ "$renderer" != tiny-skia ]; then
        echo "ui-check: the forced software run of the Library row menu drew with '$renderer'" >&2
        exit 1
    fi
    DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
        probe::fixes::p5_the_library_row_menu_shows_whole_at_the_panels_foot --nocapture
done

for case in "playlist p6_the_playlist_scrolled_past_the_song_end" \
    "rack p6_the_racks_steps_scrolled_to_their_end"; do
    panel="${case%% *}"
    probe="${case##* }"
    shot="$out_dir/p6_${panel}_end.png"
    rm -f -- "$shot"
    cargo run -q -p dawsome-app -- --theme graphite \
        --load tests/fixtures/p15_long_song.json --panels "$panel" \
        --window-size 1000x560 --scroll end --screenshot "$shot" --screenshot-after 800 \
        --quit-after 4000
    DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
        "probe::fixes::$probe" --nocapture
done

roll="$out_dir/b2_four_panels.png"
rm -f -- "$roll"
cargo run -q -p dawsome-app -- --theme graphite --load tests/fixtures/p3_roll.json \
    --panels rack,playlist,piano-roll,mixer --window-size 1000x560 --screenshot "$roll" \
    --screenshot-after 800 --quit-after 4000
DAWSOME_UI_SHOT="$roll" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::ease::b2_the_piano_roll_keeps_its_grid_under_three_other_panels --nocapture

roll="$out_dir/a5_hint_bar.png"
rm -f -- "$roll"
cargo run -q -p dawsome-app -- --theme graphite \
    --load tests/fixtures/p3_roll.json --panels piano-roll \
    --window-size 1000x560 --hints on --screenshot "$roll" --screenshot-after 800 \
    --quit-after 4000
DAWSOME_UI_SHOT="$roll" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::ease::a5_the_hint_bar_sits_under_the_panels --nocapture

roll="$out_dir/a5b_roll_at_the_foot.png"
rm -f -- "$roll"
cargo run -q -p dawsome-app -- --theme graphite \
    --load tests/fixtures/p3_roll.json --panels playlist,piano-roll \
    --window-size 1000x418 --hints on --screenshot "$roll" --screenshot-after 800 \
    --quit-after 4000
DAWSOME_UI_SHOT="$roll" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::ease::a5b_the_roll_at_the_stacks_foot_keeps_its_lane_above_the_hint_bar --nocapture

for fixture in p4_two_clips p4_loop p4_loop_off; do
    shot="$out_dir/$fixture.png"
    rm -f -- "$shot"
    cargo run -q -p dawsome-app -- --theme graphite \
        --load "tests/fixtures/$fixture.json" --panels playlist \
        --window-size 1000x560 --screenshot "$shot" --screenshot-after 800 --quit-after 4000
done
DAWSOME_UI_SHOT="$out_dir/p4_two_clips.png" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::tests::p4_screenshot_shows_the_playlist --nocapture
DAWSOME_UI_SHOT="$out_dir/p4_loop.png" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::tests::p4_loop_screenshot_lights_the_loop_strip --nocapture
DAWSOME_UI_SHOT="$out_dir/p4_loop_off.png" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::tests::p4_loop_off_screenshot_dims_the_loop_strip --nocapture

# p4_two_clips with two changes of the song's time signature (--signature-change: 3/4 from
# 768, 6/8 from 1344): their flags in the ruler's number band (an accent-toned pole and the
# readouts' glass) and the lanes' bars of the meter map, 3/4 and 6/8 bars of 288 ticks
# (probe::tests, gen_p35_expected.py's rule), its layout checked.
shot="$out_dir/p4_two_changes.png"
dump="$out_dir/p4_two_changes.json"
rm -f -- "$shot" "$dump"
cargo run -q -p dawsome-app -- --theme graphite \
    --load tests/fixtures/p4_two_clips.json --panels playlist \
    --signature-change 768:3/4 --signature-change 1344:6/8 \
    --window-size 1000x560 --screenshot "$shot" --screenshot-after 800 --quit-after 4000 \
    --dump-layout "$dump"
scripts/python.sh -I -B tests/scripts/layout_bounds.py "$dump"
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::tests::p4_with_two_changes_flags_the_ruler_and_counts_their_bars --nocapture

# A shot of mixer fixture $1 at $2, printing the renderer that drew it; further words are
# environment assignments for the run.
mixer_shot() {
    local fixture="$1" shot="$2"
    shift 2
    rm -f -- "$shot"
    env "$@" cargo run -q -p dawsome-app -- --theme graphite \
        --load "tests/fixtures/$fixture.json" --panels mixer \
        --window-size 1000x560 --screenshot "$shot" --screenshot-after 800 --quit-after 4000 \
        --stats | sed -n 's/^renderer: //p'
}
# The mixer's probes on the shots of p5_gain and p5_delay_sync named $1 and $2.
mixer_probes() {
    DAWSOME_UI_SHOT="$1" cargo test -q -p dawsome-app -- --ignored --exact \
        probe::tests::p5_screenshot_shows_the_mixer --nocapture
    DAWSOME_UI_SHOT="$1" cargo test -q -p dawsome-app -- --ignored --exact \
        probe::tests::p5_strip_names_stop_at_the_effects_area --nocapture
    DAWSOME_UI_SHOT="$2" cargo test -q -p dawsome-app -- --ignored --exact \
        probe::tests::p5_delay_screenshot_shows_the_delays_block_lit --nocapture
}
for fixture in p5_gain p5_delay_sync; do
    renderer="$(mixer_shot "$fixture" "$out_dir/$fixture.png")"
    echo "ui-check: $fixture drew with ${renderer:-no renderer}"
done
mixer_probes "$out_dir/p5_gain.png" "$out_dir/p5_delay_sync.png"
for fixture in p5_gain p5_delay_sync; do
    renderer="$(mixer_shot "$fixture" "$out_dir/${fixture}_software.png" ICED_BACKEND=tiny-skia)"
    if [ "$renderer" != tiny-skia ]; then
        echo "ui-check: the forced software run of $fixture drew with '$renderer'" >&2
        exit 1
    fi
done
mixer_probes "$out_dir/p5_gain_software.png" "$out_dir/p5_delay_sync_software.png"

shot="$out_dir/p7_picker.png"
dump="$out_dir/p7_picker.txt"
rm -f -- "$shot" "$dump"
cargo run -q -p dawsome-app -- --theme graphite \
    --cache tests/fixtures/p7_catalogue.json --open-picker instrument \
    --screenshot "$shot" --screenshot-after 1500 --quit-after 5000 --dump-picker "$dump"
printf 'Analog Lead\nBell Keys\nDawsome Test Sine\nCould not load (1)\nbroken.clap: crashed: signal 6\n' \
    | cmp - "$dump"
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::tests::p7_picker_screenshot_lists_three_instruments_and_dims_the_failed_file --nocapture

shot="$out_dir/p27_picker.png"
dump="$out_dir/p27_picker.txt"
rm -f -- "$shot" "$dump"
cargo run -q -p dawsome-app -- --theme graphite \
    --cache tests/fixtures/p27_catalogue.json --open-picker instrument \
    --screenshot "$shot" --screenshot-after 1500 --quit-after 5000 --dump-picker "$dump"
printf '%s\n' 'Dawsome Test Fail (VST3)' 'Dawsome Test Sine' 'Dawsome Test Tick (VST3)' \
    'Dawsome Test View (VST3)' 'Could not load (1)' 'Dawsome Test VST3 Crash.vst3: crashed: signal 6' |
    cmp - "$dump"
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::tests::p27_picker_screenshot_names_each_rows_format --nocapture

adder_data="$out_dir/xdg/data-adder"
rm -rf -- "$adder_data"
mkdir -p -- "$adder_data/dawsome/instruments"
cp -R tests/fixtures/instruments/. "$adder_data/dawsome/instruments/"
shot="$out_dir/a2_adder.png"
dump="$out_dir/a2_adder.txt"
rm -f -- "$shot" "$dump"
XDG_DATA_HOME="$adder_data" cargo run -q -p dawsome-app -- --theme graphite \
    --cache tests/fixtures/p7_catalogue.json --open-adder --window-size 1000x560 \
    --screenshot "$shot" --screenshot-after 1500 --quit-after 5000 --dump-picker "$dump"
printf '%s\n' 'Instrument sets' Layers Macro Pad 'Round robin' 'Starter kit' 'Kick 808' \
    'Kick 909' Snare Clap 'Hat closed' 'Hat open' 'Tom low' 'Tom mid' 'Tom high' Rim Cowbell \
    Crash Plugins 'Analog Lead' 'Bell Keys' 'Dawsome Test Sine' 'Could not load (1)' \
    'broken.clap: crashed: signal 6' 'Sample file…' | cmp - "$dump"
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::ease::a2_the_instrument_picker_shows_its_sections --nocapture

shot="$out_dir/p8_ui.png"
rm -f -- "$shot"
# The playlist's lanes kept at 32 px, as a height chosen with Alt+wheel keeps them (its settings
# file's "lane_height"), the height the clips' probe points were drawn for; the lanes fit the
# panel otherwise.
lanes_config="$out_dir/xdg/config-lanes-32"
rm -rf -- "$lanes_config"
mkdir -p -- "$lanes_config/dawsome"
printf '{"playlist":{"lane_height":32.0}}\n' > "$lanes_config/dawsome/settings.json"
# 1500 ms: the saw's waveform loads in the background; with the Library's rows drawn beside it,
# the debug build had it on screen at 1000 ms but not at 800 (and before the Library, not at 600).
XDG_CONFIG_HOME="$lanes_config" cargo run -q -p dawsome-app -- --theme graphite \
    --load tests/fixtures/p8_ui.json \
    --panels browser,playlist --browser-root tests/fixtures/browser --window-size 1000x800 \
    --screenshot "$shot" --screenshot-after 1500 --quit-after 4000
printf '{"playlist":{"lane_height":32.0}}\n' | cmp - "$lanes_config/dawsome/settings.json"
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::tests::p8_screenshot_shows_the_browser_an_audio_clip_and_an_automation_line --nocapture

# 22. The roll pulled up: whole playlist rows and the Library's seam.
shot="$out_dir/u1b_whole_rows.png"
rm -f -- "$shot"
roll_config="$out_dir/xdg/config-roll-up"
rm -rf -- "$roll_config"
mkdir -p -- "$roll_config/dawsome"
printf '{"piano_roll":{"height":2000.0}}\n' > "$roll_config/dawsome/settings.json"
XDG_CONFIG_HOME="$roll_config" cargo run -q -p dawsome-app -- --theme graphite \
    --load tests/fixtures/p4_two_clips.json --panels browser,playlist,piano-roll \
    --window-size 1000x600 --screenshot "$shot" --screenshot-after 800 --quit-after 4000
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::fixes::u1b_the_playlist_shows_whole_rows_and_the_library_its_seam --nocapture

shot="$out_dir/p8_notice.png"
rm -f -- "$shot"
PIPEWIRE_REMOTE=bogus ALSA_CONFIG_PATH=/dev/null cargo run -q -p dawsome-app -- --theme graphite \
    --load tests/fixtures/p8_notice.json --window-size 1000x560 \
    --screenshot "$shot" --screenshot-after 800 --quit-after 4000 2>/dev/null
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::tests::p8_notices_stay_on_one_line_in_the_toolbar --nocapture
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::tests::p8_toolbar_keeps_retry_and_file_whole_beside_a_notice --nocapture
for width in 960 930 900 880; do
    shot="$out_dir/p8_notice_$width.png"
    rm -f -- "$shot"
    PIPEWIRE_REMOTE=bogus ALSA_CONFIG_PATH=/dev/null cargo run -q -p dawsome-app -- --theme graphite \
        \
        --load tests/fixtures/p8_notice.json --window-size "${width}x560" \
        --screenshot "$shot" --screenshot-after 800 --quit-after 4000 2>/dev/null
    DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
        probe::tests::p8_toolbar_keeps_retry_and_file_whole_beside_a_notice --nocapture
done
for shot in "$out_dir"/p8_notice.png "$out_dir"/p8_notice_{960,930,900,880}.png; do
    DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
        probe::ease::b4_the_edit_button_is_whole_between_retry_and_file --nocapture
done

shot="$out_dir/b4_edit_menu.png"
rm -f -- "$shot"
cargo run -q -p dawsome-app -- --theme graphite \
    --load tests/fixtures/f1_four_on_floor.json --show edit-menu \
    --window-size 1000x560 --screenshot "$shot" --screenshot-after 800 --quit-after 4000
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::ease::b4_the_edit_menu_opens_under_the_edit_button --nocapture

scripts/build-test-plugins.sh >/dev/null
cache="$out_dir/p7_no_device_catalogue.json"
rm -f -- "$cache"
cargo run -q -p dawsome -- scan --plugin-path "$target_dir/test-plugins" --cache "$cache" >/dev/null
opened="$(PIPEWIRE_REMOTE=bogus ALSA_CONFIG_PATH=/dev/null cargo run -q -p dawsome-app -- \
    --load tests/fixtures/p7_sine.json --plugin-path "$target_dir/test-plugins" --cache "$cache" \
    --open-plugin channel:1 --quit-after 6000 2>/dev/null)"
if [ "$opened" != 'opened Channel(ChannelId(1)): Generic' ]; then
    echo "ui-check: with no audio device the test sine's panel did not open: '$opened'" >&2
    exit 1
fi

shot="$out_dir/p9_settings_none.png"
rm -f -- "$shot"
cargo run -q -p dawsome-app -- --theme graphite \
    --panels settings --midi-ports none --window-size 720x560 \
    --screenshot "$shot" --screenshot-window settings --screenshot-after 800 --quit-after 4000
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::tests::p9_settings_screenshot_says_no_port_was_found --nocapture

shot="$out_dir/p9_settings_ports.png"
ports_config="$out_dir/xdg/config-two-ports"
rm -rf -- "$ports_config" "$shot"
mkdir -p -- "$ports_config/dawsome"
printf '{"midi_inputs":["Port A","Port B"]}\n' > "$ports_config/dawsome/settings.json"
XDG_CONFIG_HOME="$ports_config" cargo run -q -p dawsome-app -- --theme graphite --panels settings \
    --midi-ports "Port A,Port B" --window-size 720x560 \
    --screenshot "$shot" --screenshot-window settings --screenshot-after 800 --quit-after 4000
printf '{"midi_inputs":["Port A","Port B"]}\n' | cmp - "$ports_config/dawsome/settings.json"
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::tests::p9_settings_screenshot_ticks_the_two_ports_that_play --nocapture

shot="$out_dir/p9_settings_radio.png"
radio_config="$out_dir/xdg/config-settings-radio"
rm -rf -- "$radio_config" "$shot"
mkdir -p -- "$radio_config/dawsome"
radio='{"midi_inputs":["Port A","Port B"],"audio_output":"Probe device"}'
printf '%s\n' "$radio" > "$radio_config/dawsome/settings.json"
XDG_CONFIG_HOME="$radio_config" cargo run -q -p dawsome-app -- --theme graphite --panels settings \
    --midi-ports "Port A,Port B" --window-size 720x560 --null-output \
    --screenshot "$shot" --screenshot-window settings --screenshot-after 800 --quit-after 4000
printf '%s\n' "$radio" | cmp - "$radio_config/dawsome/settings.json"
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::tests::p9_settings_marks_the_chosen_output_in_the_accent --nocapture

shot="$out_dir/p9_settings_reset.png"
reset_config="$out_dir/xdg/config-settings-tall"
rm -rf -- "$reset_config" "$shot"
mkdir -p -- "$reset_config/dawsome"
tall='{"midi_inputs":[]}'
printf '%s\n' "$tall" > "$reset_config/dawsome/settings.json"
XDG_CONFIG_HOME="$reset_config" cargo run -q -p dawsome-app -- --theme graphite --panels settings \
    --midi-ports none --window-size 720x900 \
    --screenshot "$shot" --screenshot-window settings --screenshot-after 800 --quit-after 4000
printf '%s\n' "$tall" | cmp - "$reset_config/dawsome/settings.json"
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::tests::p9_settings_general_page_ends_with_the_reset_button --nocapture

shot="$out_dir/t2_settings_least.png"
least_config="$out_dir/xdg/config-settings-least"
rm -rf -- "$least_config" "$shot"
mkdir -p -- "$least_config/dawsome"
least='{"midi_inputs":["Port A","Port B"]}'
printf '%s\n' "$least" > "$least_config/dawsome/settings.json"
XDG_CONFIG_HOME="$least_config" cargo run -q -p dawsome-app -- --theme graphite --panels settings \
    --midi-ports "Port A,Port B" --window-size 420x240 \
    --screenshot "$shot" --screenshot-window settings --screenshot-after 800 --quit-after 4000
printf '%s\n' "$least" | cmp - "$least_config/dawsome/settings.json"
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::fixes::t2_the_least_settings_window_keeps_its_tabs_and_first_group --nocapture

shot="$out_dir/p9_settings_1400.png"
dump="$out_dir/p9_settings_1400.json"
wide_config="$out_dir/xdg/config-settings-wide"
rm -rf -- "$wide_config" "$shot" "$dump"
mkdir -p -- "$wide_config/dawsome"
wide='{"midi_inputs":["Port A","Port B"]}'
printf '%s\n' "$wide" > "$wide_config/dawsome/settings.json"
XDG_CONFIG_HOME="$wide_config" cargo run -q -p dawsome-app -- --theme graphite \
    --panels settings --midi-ports "Port A,Port B" --window-size 1400x700 --screenshot "$shot" \
    --screenshot-window settings --screenshot-after 800 --quit-after 4000 --dump-layout "$dump"
printf '%s\n' "$wide" | cmp - "$wide_config/dawsome/settings.json"
scripts/python.sh -I -B tests/scripts/layout_bounds.py "$dump"
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::tests::p9_settings_general_page_stands_in_three_columns --nocapture

shot="$out_dir/p9_stretch_ui.png"
stretch_cache="$out_dir/stretch-cache"
rm -rf -- "$stretch_cache" "$shot"
mkdir -p -- "$stretch_cache"
cargo run -q -p dawsome-app -- --theme graphite \
    --load tests/fixtures/p9_stretch_ui.json --panels playlist \
    --cache-dir "$stretch_cache" --window-size 1000x560 \
    --screenshot "$shot" --screenshot-after 1500 --quit-after 5000
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::tests::p9_stretch_screenshot_names_the_stretch_after_the_file --nocapture

library_config="$out_dir/xdg/config-library"
rm -rf -- "$library_config"
mkdir -p -- "$library_config/dawsome"
printf '{"midi_inputs":["Port A"]}\n' > "$library_config/dawsome/settings.json"
for backend in picked tiny-skia; do
    forced=()
    suffix=
    if [ "$backend" = tiny-skia ]; then
        forced=(ICED_BACKEND=tiny-skia)
        suffix=_software
    fi
    shot="$out_dir/p10_library$suffix.png"
    rm -f -- "$shot"
    renderer="$(env "${forced[@]}" XDG_CONFIG_HOME="$library_config" cargo run -q -p dawsome-app -- --theme graphite \
        \
        --load tests/fixtures/p10_library.json --panels browser --browser-root tests/fixtures/browser \
        --cache tests/fixtures/p7_catalogue.json --midi-ports "Port A,Port B" \
        --window-size 1000x908 --screenshot "$shot" --screenshot-after 800 --quit-after 4000 \
        --stats | sed -n 's/^renderer: //p')"
    echo "ui-check: p10_library drew with ${renderer:-no renderer}"
    if [ "$backend" = tiny-skia ] && [ "$renderer" != tiny-skia ]; then
        echo "ui-check: the forced software run of p10_library drew with '$renderer'" >&2
        exit 1
    fi
    printf '{"midi_inputs":["Port A"]}\n' | cmp - "$library_config/dawsome/settings.json"
    DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
        probe::tests::p10_library_screenshot_shows_the_sections_counts_and_device_links --nocapture

    shot="$out_dir/p10_library_empty$suffix.png"
    rm -f -- "$shot"
    renderer="$(env "${forced[@]}" cargo run -q -p dawsome-app -- --theme graphite \
        --panels browser \
        --browser-root tests/fixtures/browser --midi-ports none --window-size 1000x860 \
        --screenshot "$shot" --screenshot-after 800 --quit-after 4000 --stats \
        | sed -n 's/^renderer: //p')"
    echo "ui-check: the empty Library drew with ${renderer:-no renderer}"
    if [ "$backend" = tiny-skia ] && [ "$renderer" != tiny-skia ]; then
        echo "ui-check: the forced software run of the empty Library drew with '$renderer'" >&2
        exit 1
    fi
    DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
        probe::tests::p10_library_screenshot_hints_what_is_empty --nocapture
done

sets_data="$out_dir/xdg/data-sets"
rm -rf -- "$sets_data"
mkdir -p -- "$sets_data/dawsome/instruments"
cp -R tests/fixtures/instruments/. "$sets_data/dawsome/instruments/"
for backend in picked tiny-skia; do
    forced=()
    suffix=
    if [ "$backend" = tiny-skia ]; then
        forced=(ICED_BACKEND=tiny-skia)
        suffix=_software
    fi
    shot="$out_dir/p11_library$suffix.png"
    rm -f -- "$shot"
    renderer="$(env "${forced[@]}" XDG_DATA_HOME="$sets_data" cargo run -q -p dawsome-app -- --theme graphite \
        \
        --panels browser --browser-root tests/fixtures/browser --midi-ports none \
        --window-size 1000x908 --screenshot "$shot" --screenshot-after 800 --quit-after 4000 \
        --stats | sed -n 's/^renderer: //p')"
    echo "ui-check: the Library with sets drew with ${renderer:-no renderer}"
    if [ "$backend" = tiny-skia ] && [ "$renderer" != tiny-skia ]; then
        echo "ui-check: the forced software run of the Library with sets drew with '$renderer'" >&2
        exit 1
    fi
    DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
        probe::tests::p11_library_screenshot_lists_the_instrument_sets --nocapture
done

for backend in picked tiny-skia; do
    forced=()
    suffix=
    if [ "$backend" = tiny-skia ]; then
        forced=(ICED_BACKEND=tiny-skia)
        suffix=_software
    fi
    shot="$out_dir/v2_library_preview$suffix.png"
    rm -f -- "$shot"
    renderer="$(env "${forced[@]}" XDG_DATA_HOME="$sets_data" cargo run -q -p dawsome-app -- --theme graphite \
        \
        --panels browser --browser-root tests/fixtures/browser --midi-ports none \
        --library-preview "$sets_data/dawsome/instruments/pad/pad.sfz" \
        --window-size 1000x800 --screenshot "$shot" --screenshot-after 800 --quit-after 4000 \
        --stats | sed -n 's/^renderer: //p')"
    echo "ui-check: the Library previewing Pad drew with ${renderer:-no renderer}"
    if [ "$backend" = tiny-skia ] && [ "$renderer" != tiny-skia ]; then
        echo "ui-check: the forced software run of the Library previewing Pad drew with '$renderer'" >&2
        exit 1
    fi
    DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
        probe::tests::v2_the_library_marks_the_set_it_previews --nocapture
done

for backend in picked tiny-skia; do
    forced=()
    suffix=
    if [ "$backend" = tiny-skia ]; then
        forced=(ICED_BACKEND=tiny-skia)
        suffix=_software
    fi
    for case in "k3_keys_page --panels settings --settings-page keys --window-size 720x560 --screenshot-window settings k3_the_keys_page_draws_the_piano_row" \
        "k4_callout --load tests/fixtures/f1_four_on_floor.json --callouts on k4_the_keyboard_note_rings_the_switch_and_points_at_it"; do
        read -r -a rest <<<"$case"
        name="${rest[0]}"
        probe="${rest[-1]}"
        rest=("${rest[@]:1:${#rest[@]}-2}")
        shot="$out_dir/$name$suffix.png"
        rm -f -- "$shot"
        renderer="$(env "${forced[@]}" cargo run -q -p dawsome-app -- --theme graphite \
            "${rest[@]}" \
            --screenshot "$shot" --screenshot-after 1200 --quit-after 4500 \
            --stats | sed -n 's/^renderer: //p')"
        echo "ui-check: $name drew with ${renderer:-no renderer}"
        if [ "$backend" = tiny-skia ] && [ "$renderer" != tiny-skia ]; then
            echo "ui-check: the forced software run of $name drew with '$renderer'" >&2
            exit 1
        fi
        DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
            "probe::keys::$probe" --nocapture
    done
done

shot="$out_dir/k6_playlist_maximized.png"
rm -f -- "$shot"
cargo run -q -p dawsome-app -- --theme graphite --load tests/fixtures/k6_forty_tracks.json \
    --panels browser,rack,playlist --window-size 1920x1080 --hints on \
    --screenshot "$shot" --screenshot-after 1200 --quit-after 4500
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::keys::k6_the_playlist_reaches_the_hint_bar --nocapture

shot="$out_dir/h1_help_window.png"
rm -f -- "$shot"
env -u DAWSOME_HELP_DIR cargo run -q -p dawsome-app -- --theme graphite \
    --show help --screenshot-window help \
    --null-output --midi-ports none \
    --screenshot "$shot" --screenshot-after 1200 --quit-after 4500
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::help::h1_the_help_window_shows_its_contents_its_page_and_a_picture --nocapture

for stage in "j1_jam_prompt p36_band --show jam" \
    "j1_jam_window p36_band --show jam-window --screenshot-window jam" \
    "j1_music_page p36_keyed --panels settings --settings-page music --screenshot-window settings"; do
    read -r name project flags <<<"$stage"
    shot="$out_dir/$name.png"
    dump="$out_dir/$name.json"
    rm -f -- "$shot" "$dump"
    cargo run -q -p dawsome-app -- --theme graphite --load "tests/fixtures/$project.json" \
        --null-output --midi-ports none --window-size 1000x560 $flags \
        --screenshot "$shot" --screenshot-after 1200 --quit-after 4000 --dump-layout "$dump"
    scripts/python.sh -I -B tests/scripts/layout_bounds.py "$dump"
done

for theme in graphite slate gilt garnet fjord; do
    shot="$out_dir/mt1_meters_$theme.png"
    dump="$out_dir/mt1_meters_$theme.json"
    rm -f -- "$shot" "$dump"
    cargo run -q -p dawsome-app -- --theme "$theme" --load tests/fixtures/f1_four_on_floor.json \
        --null-output --midi-ports none --panels meters --screenshot-window meters \
        --screenshot "$shot" --screenshot-after 1200 --quit-after 4000 --dump-layout "$dump"
    scripts/python.sh -I -B tests/scripts/layout_bounds.py "$dump"
    if [ "$theme" = graphite ]; then
        DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
            probe::meters::mt1_the_meters_window_shows_its_grounds_and_its_readouts --nocapture
    elif ! cmp -s -- "$dump" "$out_dir/mt1_meters_graphite.json"; then
        echo "ui-check: the Meters window's layout in $theme differs from Graphite's" >&2
        exit 1
    fi
done
shot="$out_dir/mt2_meters_playing.png"
rm -f -- "$shot"
cargo run -q -p dawsome-app -- --theme graphite --load tests/fixtures/f1_four_on_floor.json \
    --null-output --midi-ports none --panels meters --screenshot-window meters --play \
    --screenshot "$shot" --screenshot-after 1200 --quit-after 4000
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::meters::mt2_the_spectrum_rises_while_f1_plays --nocapture

# 21. The zoom: F1 with the Library, the rack and the playlist at 100,
# 125, 150 and 200 %, each 1920 x 1080 device pixels (the window's own size given, which the system's pixels
# are the zoom times), with the software renderer (its bytes follow no GPU or driver). As each
# shot is taken its layout is dumped (--dump-layout) and checked: the zoom asked, and no text
# cut short, no text over text, nothing outside the window but what scrolls
# (tests/scripts/layout_bounds.py). No pixel is pinned at these zooms: the probes above run at
# 100 %.
for case in "1920x1080 100" "1536x864 125" "1280x720 150" "960x540 200"; do
    size="${case% *}"
    zoom="${case#* }"
    shot="$out_dir/z1_zoom_$zoom.png"
    dump="$out_dir/z1_zoom_$zoom.json"
    rm -f -- "$shot" "$dump"
    renderer="$(ICED_BACKEND=tiny-skia cargo run -q -p dawsome-app -- --theme graphite \
        --load tests/fixtures/f1_four_on_floor.json --panels browser,rack,playlist \
        --window-size "$size" --zoom "$zoom" --screenshot "$shot" --screenshot-after 1500 \
        --quit-after 5000 --dump-layout "$dump" --stats | sed -n 's/^renderer: //p')"
    if [ "$renderer" != tiny-skia ]; then
        echo "ui-check: the zoom's shot at $zoom % drew with '$renderer', not the software renderer" >&2
        exit 1
    fi
    scripts/python.sh -I -c 'import json, sys
dump = json.load(open(sys.argv[1]))
if dump["zoom"] != int(sys.argv[2]):
    sys.exit("ui-check: the shot at " + sys.argv[2] + " % was drawn at " + str(dump["zoom"]) + " %")' \
        "$dump" "$zoom"
    scripts/python.sh -I -B tests/scripts/layout_bounds.py "$dump"
    scripts/python.sh -I tests/scripts/signature_readout.py "$dump" 4/4
done

# 23. The themes: 21's shot at 100 % again in each theme but Graphite (--theme graphite),
# which every probe above runs in. A theme changes colours alone, so each shot's layout dump must
# be 21's at 100 % byte for byte as well as pass its checks; five of the palette's colours are
# probed against the theme's own. Then the synth window in Gilt, its console drawn in the
# theme's chocolate lacquer and gold: no pixel pinned, kept in the output dir to look at.
for theme in slate gilt garnet fjord; do
    shot="$out_dir/th1_$theme.png"
    dump="$out_dir/th1_$theme.json"
    rm -f -- "$shot" "$dump"
    renderer="$(ICED_BACKEND=tiny-skia cargo run -q -p dawsome-app -- \
        --load tests/fixtures/f1_four_on_floor.json --panels browser,rack,playlist \
        --window-size 1920x1080 --zoom 100 --theme "$theme" --screenshot "$shot" \
        --screenshot-after 1500 --quit-after 5000 --dump-layout "$dump" --stats \
        | sed -n 's/^renderer: //p')"
    if [ "$renderer" != tiny-skia ]; then
        echo "ui-check: the $theme shot drew with '$renderer', not the software renderer" >&2
        exit 1
    fi
    scripts/python.sh -I -B tests/scripts/layout_bounds.py "$dump"
    if ! cmp -s -- "$dump" "$out_dir/z1_zoom_100.json"; then
        echo "ui-check: the layout in $theme differs from Graphite's (z1_zoom_100.json)" >&2
        exit 1
    fi
    DAWSOME_UI_SHOT="$shot" DAWSOME_UI_THEME="$theme" cargo test -q -p dawsome-app -- \
        --ignored --exact probe::theme::th1_the_main_window_draws_its_themes_colours --nocapture
done
shot="$out_dir/th2_synth_gilt.png"
rm -f -- "$shot"
cargo run -q -p dawsome-app -- --load tests/fixtures/p33_sine.json --window-size 1000x700 \
    --open-instrument channel:1 --theme gilt --screenshot "$shot" \
    --screenshot-window instrument --screenshot-after 1200 --quit-after 4500
if [ ! -s "$shot" ]; then
    echo "ui-check: no shot of the synth window in Gilt" >&2
    exit 1
fi
echo "ui-check: the synth window in Gilt, to look at: $shot"

# 24. An accent of the user's own, for the run alone (--accent): the main window as 21's 100 %
# shot, its layout the same byte for byte, its lit controls in the accent and its content colours
# its own; the Settings window's Theme page showing it on the accent's row and keeping each
# theme's key in its set's own colours. The colour is the generator's probe blue.
accent='#3FA7D6'
shot="$out_dir/ac1_accent.png"
dump="$out_dir/ac1_accent.json"
rm -f -- "$shot" "$dump"
renderer="$(ICED_BACKEND=tiny-skia cargo run -q -p dawsome-app -- --theme graphite \
    --load tests/fixtures/f1_four_on_floor.json --panels browser,rack,playlist \
    --window-size 1920x1080 --zoom 100 --accent "$accent" --screenshot "$shot" \
    --screenshot-after 1500 --quit-after 5000 --dump-layout "$dump" --stats \
    | sed -n 's/^renderer: //p')"
if [ "$renderer" != tiny-skia ]; then
    echo "ui-check: the accent's shot drew with '$renderer', not the software renderer" >&2
    exit 1
fi
if ! cmp -s -- "$dump" "$out_dir/z1_zoom_100.json"; then
    echo "ui-check: the layout with an accent of one's own differs from z1_zoom_100.json" >&2
    exit 1
fi
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::accent::ac1_the_main_window_draws_the_users_accent_and_keeps_its_content_colours \
    --nocapture
shot="$out_dir/ac2_settings_accent.png"
rm -f -- "$shot"
ICED_BACKEND=tiny-skia cargo run -q -p dawsome-app -- --theme graphite \
    --panels settings --settings-page theme \
    --midi-ports none --window-size 720x560 --accent "$accent" --screenshot "$shot" \
    --screenshot-window settings --screenshot-after 800 --quit-after 4000
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::accent::ac2_the_settings_window_shows_the_users_accent_on_the_swatch_and_the_wheel \
    --nocapture
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::accent::ac3_the_theme_keys_keep_their_sets_own_colours --nocapture
if grep -qs ui_accent -- "$XDG_CONFIG_HOME/dawsome/settings.json"; then
    echo "ui-check: a run with --accent wrote the accent into the settings file" >&2
    exit 1
fi
# The piano roll's notes in a colour of the user's own, for the run alone (--note-color, the
# generator's yellow-green): p3_roll's lead and its stems in it, the kick's ghosts in their own.
shot="$out_dir/ac4_note_color.png"
rm -f -- "$shot"
cargo run -q -p dawsome-app -- --theme graphite \
    --load tests/fixtures/p3_roll.json --panels piano-roll \
    --window-size 1000x560 --note-color '#E8F04A' --screenshot "$shot" \
    --screenshot-after 800 --quit-after 4000
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::accent::ac4_the_piano_roll_draws_its_notes_and_stems_in_the_users_colour --nocapture
if grep -qs ui_note_color -- "$XDG_CONFIG_HOME/dawsome/settings.json"; then
    echo "ui-check: a run with --note-color wrote the colour into the settings file" >&2
    exit 1
fi

# 17. VST3 plugin windows. The windows carry the class dawsome-test (the tests set it), so a desktop
# rule keeps them off the user's screen and focus; any such window still open after a test fails
# the check.
no_test_window_left() {
    if ! command -v xprop >/dev/null; then
        echo "ui-check: xprop not installed: the open-window check after $1 is skipped"
        return
    fi
    local window
    for window in $(xprop -root _NET_CLIENT_LIST | sed -n 's/.*# //p' | tr ',' ' '); do
        if xprop -id "$window" WM_CLASS 2>/dev/null | grep -q '"dawsome-test"'; then
            echo "ui-check: $1 left a window of class dawsome-test open: $window" >&2
            exit 1
        fi
    done
}
window_home="$out_dir/window-home"
# The tests run with a temp HOME; cargo and rustup keep finding the toolchain where it is.
toolchain=(RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}" CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}")
for test in w3_an_editor_opens_embedded_in_our_window w4_an_editor_resizes_its_window_inside_its_call \
    w5_a_users_resize_is_held_by_the_editors_constraint \
    w6_the_frames_run_loop_serves_the_editors_file_descriptors \
    w7_our_focus_reaches_the_editor_as_xembed_messages w8_an_editor_closes_on_every_way_out \
    w9_twenty_editors_opened_and_closed_leave_nothing \
    w11_a_key_to_our_window_is_offered_to_the_editor_first; do
    rm -rf -- "$window_home"
    mkdir -p -- "$window_home"
    env "${toolchain[@]}" HOME="$window_home" cargo test -q -p dawsome-host-vst3 --test windows -- \
        --ignored --exact "$test" --nocapture
    no_test_window_left "$test"
done
# 17b. CLAP plugin windows, each alone with a temp HOME, as the VST3 ones.
for test in c1_an_interface_opens_embedded_in_our_window c2_a_plugins_request_resizes_our_window \
    c3_a_users_resize_is_held_by_the_interface_and_our_window_follows \
    c4_a_resize_asked_of_the_window_manager_ends_where_the_interface_holds_it; do
    rm -rf -- "$window_home"
    mkdir -p -- "$window_home"
    env "${toolchain[@]}" HOME="$window_home" cargo test -q -p dawsome-host-clap --test windows -- \
        --ignored --exact "$test" --nocapture
    no_test_window_left "$test"
done
rm -rf -- "$window_home"
mkdir -p -- "$window_home"
for test in surge_xt_holds_our_window_to_its_interface \
    surge_xt_hears_its_keys_itself_and_ours_only_reach_our_window \
    surge_xt_keys_reach_us_while_its_window_has_the_focus; do
    rm -rf -- "$window_home"
    mkdir -p -- "$window_home"
    env "${toolchain[@]}" HOME="$window_home" cargo test -q -p dawsome-host-clap --test real_windows -- \
        --ignored --exact "$test" --nocapture
    no_test_window_left "Surge XT's CLAP interface ($test)"
done
cargo test -q -p dawsome-app --test plugin_window_keys -- --ignored --nocapture
no_test_window_left "the typing keyboard in a plugin window"
# W10: the app opens the View's editor embedded from --open-plugin and quits with it open; the
# sine, which has no editor, opens its parameter window. No audio device or MIDI port is opened.
vst3_cache="$out_dir/p29_catalogue.json"
rm -f -- "$vst3_cache"
cargo run -q -p dawsome -- scan --plugin-path "$target_dir/test-plugins-vst3" --cache "$vst3_cache" \
    >/dev/null
for case in "p29_vst3_view.json Embedded" "p27_vst3_sine.json Generic"; do
    read -r fixture editor <<<"$case"
    opened="$(cargo run -q -p dawsome-app -- --load "tests/fixtures/$fixture" \
        --plugin-path "$target_dir/test-plugins-vst3" --cache "$vst3_cache" --null-output \
        --midi-ports none --open-plugin channel:1 --quit-after 3000 2>/dev/null)"
    if [ "$opened" != "opened Channel(ChannelId(1)): $editor" ]; then
        echo "ui-check: $fixture's plugin did not open as $editor: '$opened'" >&2
        exit 1
    fi
    no_test_window_left "the app on $fixture"
done
# 18: the parameter window, on the VST3 test gain, then on Surge XT's VST3 scrolled to its end.
params_dump="$out_dir/p27_params.txt"
shot="$out_dir/p27_params.png"
rm -f -- "$params_dump" "$shot"
cargo run -q -p dawsome-app -- --theme graphite --load tests/fixtures/p27_vst3_fx.json \
    --plugin-path "$target_dir/test-plugins-vst3" --cache "$vst3_cache" --null-output \
    --midi-ports none --open-plugin effect:1 --dump-params "$params_dump" \
    --screenshot "$shot" --screenshot-after 2000 --screenshot-window params --quit-after 3500 \
    >/dev/null 2>&1
python3 -I - "$params_dump" <<'PY'
import json, sys
fixture = json.load(open("tests/fixtures/p27_vst3_fx.json", encoding="utf-8"))
insert = next(insert for insert in fixture["mixer"]["inserts"] if insert["effects"])
effect = insert["effects"][0]
title = f"{insert['name']} slot {effect['slot'] + 1} — {effect['processor']['name']}"
rows = json.load(open("tests/fixtures/p28_expected.json", encoding="utf-8"))["steps"]["gain_rows"]
lines = open(sys.argv[1], encoding="utf-8").read().splitlines()
names = [line.split("\t")[0] for line in lines[1:]]
if lines[:1] != [title] or names != rows:
    sys.exit(f"ui-check: the parameter window lists {lines!r}, not {title!r} over {rows!r}")
PY
DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
    probe::params::p1_the_parameter_window_heads_its_list_and_draws_its_rows --nocapture
no_test_window_left "the parameter window on p27_vst3_fx"
surge_vst3="$target_dir/surge/linux-x86_64-vst3"
if [ -d "$surge_vst3/Surge XT.vst3" ]; then
    params_home="$out_dir/params-home"
    rm -rf -- "$params_home"
    mkdir -p -- "$params_home"
    surge_cache="$out_dir/surge_vst3_catalogue.json"
    surge_project="$out_dir/surge_vst3.json"
    shot="$out_dir/surge_params_end.png"
    rm -f -- "$surge_cache" "$shot"
    env "${toolchain[@]}" HOME="$params_home" cargo run -q -p dawsome -- scan \
        --plugin-path "$surge_vst3" --cache "$surge_cache" >/dev/null
    # p27's VST3 sine project with Surge XT's VST3 on its channel instead, in its default state.
    python3 -I - "$surge_cache" "$surge_project" <<'PY'
import json, sys
catalogue = json.load(open(sys.argv[1], encoding="utf-8"))
plugin = next(plugin for record in catalogue["files"] for plugin in record.get("plugins", [])
              if plugin["name"] == "Surge XT")
project = json.load(open("tests/fixtures/p27_vst3_sine.json", encoding="utf-8"))
project["channels"][0]["name"] = "Surge XT (VST3)"
project["channels"][0]["processor"] = {"id": f"vst3:{plugin['id']}", "name": "Surge XT"}
json.dump(project, open(sys.argv[2], "w", encoding="utf-8"))
PY
    env "${toolchain[@]}" HOME="$params_home" cargo run -q -p dawsome-app -- --theme graphite \
        --load "$surge_project" --plugin-path "$surge_vst3" --cache "$surge_cache" --null-output \
        --midi-ports none --open-params channel:1 --scroll end \
        --screenshot "$shot" --screenshot-after 6000 --screenshot-window params --quit-after 8000 \
        >/dev/null 2>&1
    DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
        probe::params::p2_a_long_list_scrolled_to_its_end_builds_its_last_rows --nocapture
    no_test_window_left "Surge XT's parameter window"
else
    echo "ui-check: Surge XT's VST3 is not fetched (scripts/fetch-surge.sh --vst3): its parameter window is skipped"
fi
# 18b: the Presets page.
tests/scripts/presets_page.sh "$out_dir/presets-page"
no_test_window_left "the Presets page"
# 20: the sample editor on p30_fades_stereo's sampler, frames 2..6 selected, with the renderer
# the toolkit picks and with the software renderer forced.
for backend in picked tiny-skia; do
    forced=()
    suffix=
    if [ "$backend" = tiny-skia ]; then
        forced=(ICED_BACKEND=tiny-skia)
        suffix=_software
    fi
    shot="$out_dir/p30_sample_editor$suffix.png"
    rm -f -- "$shot"
    renderer="$(env "${forced[@]}" cargo run -q -p dawsome-app -- --theme graphite \
        --load tests/fixtures/p30_fades_stereo.json --null-output --midi-ports none \
        --open-sample-editor channel:1 --sample-editor-select 2-6 --screenshot "$shot" \
        --screenshot-after 1500 --screenshot-window sample-editor --quit-after 3000 --stats \
        | sed -n 's/^renderer: //p')"
    echo "ui-check: the sample editor drew with ${renderer:-no renderer}"
    if [ "$backend" = tiny-skia ] && [ "$renderer" != tiny-skia ]; then
        echo "ui-check: the forced software run of the sample editor drew with '$renderer'" >&2
        exit 1
    fi
    DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
        probe::sample_editor::e1_the_editor_draws_two_lanes_the_selection_and_its_foot_line \
        --nocapture
    no_test_window_left "the sample editor on p30_fades_stereo"
done
# 20b: the sample editor with six slice markers (p41_at_markers_plain), in each theme, its layout
# dumped and checked by layout_bounds.py and the same byte for byte in every theme; the
# markers' handles and dashed lines probed in Graphite; then at its least size, 560x320
# (--sample-editor-size), its layout checked: every row's buttons whole, Save as new file… and
# Close on a line of their own.
for theme in graphite slate gilt garnet fjord; do
    shot="$out_dir/se2_slice_markers_$theme.png"
    dump="$out_dir/se2_slice_markers_$theme.json"
    rm -f -- "$shot" "$dump"
    cargo run -q -p dawsome-app -- --theme "$theme" \
        --load tests/fixtures/p41_at_markers_plain.json --null-output --midi-ports none \
        --open-sample-editor channel:1 --screenshot "$shot" --screenshot-after 1500 \
        --screenshot-window sample-editor --quit-after 3000 --dump-layout "$dump" >/dev/null
    scripts/python.sh -I -B tests/scripts/layout_bounds.py "$dump"
    if [ "$theme" = graphite ]; then
        DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
            probe::sample_editor::e2_the_editor_draws_each_slice_marker_as_a_ringed_handle_over_a_dashed_line \
            --nocapture
    elif ! cmp -s -- "$dump" "$out_dir/se2_slice_markers_graphite.json"; then
        echo "ui-check: the sample editor's layout in $theme differs from Graphite's" >&2
        exit 1
    fi
    no_test_window_left "the sample editor's slice markers in $theme"
done
shot="$out_dir/se2_slice_markers_least.png"
dump="$out_dir/se2_slice_markers_least.json"
rm -f -- "$shot" "$dump"
cargo run -q -p dawsome-app -- --theme graphite \
    --load tests/fixtures/p41_at_markers_plain.json --null-output --midi-ports none \
    --open-sample-editor channel:1 --sample-editor-size 560x320 --screenshot "$shot" \
    --screenshot-after 1500 --screenshot-window sample-editor --quit-after 3000 \
    --dump-layout "$dump" >/dev/null
scripts/python.sh -I -B tests/scripts/layout_bounds.py "$dump"
no_test_window_left "the sample editor at its least size"
# 20c: the sample editor after Find hits: gen_p42's drums with two slice markers placed by hand
# and those found at 50 and at 90 (p42_drums_50/90.json), in Graphite: the hand's handles discs in
# the accent, the found ones hollow rings in the dimmed accent (probe::sample_editor's e3); its
# layout checked; then at the least size, where the Slices row breaks before Slice to keys,
# its layout checked: nothing cut.
for case in 50 90; do
    shot="$out_dir/se3_found_hits_$case.png"
    dump="$out_dir/se3_found_hits_$case.json"
    rm -f -- "$shot" "$dump"
    cargo run -q -p dawsome-app -- --theme graphite \
        --load "tests/fixtures/p42_drums_$case.json" --null-output --midi-ports none \
        --open-sample-editor channel:1 --screenshot "$shot" --screenshot-after 1500 \
        --screenshot-window sample-editor --quit-after 3000 --dump-layout "$dump" >/dev/null
    scripts/python.sh -I -B tests/scripts/layout_bounds.py "$dump"
    DAWSOME_UI_SHOT="$shot" cargo test -q -p dawsome-app -- --ignored --exact \
        "probe::sample_editor::e3_found_hits_at_${case}_are_hollow_and_dimmer_than_hand_placed_markers" \
        --nocapture
    no_test_window_left "the sample editor's found hits at $case"
done
shot="$out_dir/se3_found_hits_least.png"
dump="$out_dir/se3_found_hits_least.json"
rm -f -- "$shot" "$dump"
cargo run -q -p dawsome-app -- --theme graphite \
    --load tests/fixtures/p42_drums_90.json --null-output --midi-ports none \
    --open-sample-editor channel:1 --sample-editor-size 560x320 --screenshot "$shot" \
    --screenshot-after 1500 --screenshot-window sample-editor --quit-after 3000 \
    --dump-layout "$dump" >/dev/null
scripts/python.sh -I -B tests/scripts/layout_bounds.py "$dump"
no_test_window_left "the sample editor's found hits at its least size"
# 20d: the sample editor on a sampler playing its slices from keys (gen_p43's p43_keys), whose
# Slices row holds Slice to keys and Play to end, at its first size (900x440) and its least
# (560x320), in Graphite and Slate: each layout checked (nothing cut, a row breaking only between
# its groups where it must) and the same byte for byte in both themes.
for size in 900x440 560x320; do
    for theme in graphite slate; do
        shot="$out_dir/se4_keyed_slices_${size}_$theme.png"
        dump="$out_dir/se4_keyed_slices_${size}_$theme.json"
        rm -f -- "$shot" "$dump"
        cargo run -q -p dawsome-app -- --theme "$theme" \
            --load tests/fixtures/p43_keys.json --null-output --midi-ports none \
            --open-sample-editor channel:1 --sample-editor-size "$size" --screenshot "$shot" \
            --screenshot-after 1500 --screenshot-window sample-editor --quit-after 3000 \
            --dump-layout "$dump" >/dev/null
        scripts/python.sh -I -B tests/scripts/layout_bounds.py "$dump"
        if [ "$theme" = slate ] && ! cmp -s -- "$dump" "$out_dir/se4_keyed_slices_${size}_graphite.json"; then
            echo "ui-check: the keyed-slice editor's layout in Slate differs from Graphite's" >&2
            exit 1
        fi
        no_test_window_left "the sample editor on keyed slices at $size in $theme"
    done
done
for test in surge_xt_opens_its_editor dexed_opens_its_editor js80p_opens_its_editor \
    dpf_3_band_eq_opens_its_editor lsp_limiter_stereo_opens_its_editor; do
    cargo test -q -p dawsome-host-vst3 --test real_windows -- --ignored --exact "$test" --nocapture
    no_test_window_left "$test"
done
cargo test -q -p dawsome-app --test desktop_drop -- --ignored --nocapture
no_test_window_left "the desktop drop"

# 25. "4K": the main window on the 3840 x 2160 monitor, where there is one.
four_k="$(xrandr --listmonitors 2>/dev/null |
    sed -n 's|.* 3840/[0-9]*x2160/[0-9]*+\([0-9-]*\)+\([0-9-]*\) .*|\1 \2|p' | head -n 1)"
if [ -z "$four_k" ]; then
    echo "ui-check: 4K: no 3840 x 2160 monitor (xrandr --listmonitors): the stage is skipped"
else
    read -r four_k_x four_k_y <<<"$four_k"
    probe_dump="$out_dir/4k_scale.json"
    rm -f -- "$probe_dump"
    DAWSOME_APP_ID=dawsome-test-4k DAWSOME_WINDOW_SYSTEM=x11 cargo run -q -p dawsome-app -- --theme graphite \
        \
        --window-size 400x300 --screenshot "$out_dir/4k_scale.png" --dump-layout "$probe_dump" \
        --screenshot-after 800 --quit-after 2000
    # The desktop's scale, as the app reports it, and the monitor's place and size over it.
    place_and_size="$(scripts/python.sh -I -c '
import json, math, sys
scale = json.load(open(sys.argv[1]))["scale_factor"]
x, y = (math.floor(int(value) / scale) for value in sys.argv[2:4])
print(f"{x},{y} {math.floor(3840 / scale)}x{math.floor(2160 / scale)} {scale}")
' "$probe_dump" "$four_k_x" "$four_k_y")"
    read -r four_k_place four_k_size four_k_scale <<<"$place_and_size"
    echo "ui-check: 4K: the monitor at +$four_k_x+$four_k_y, the desktop's scale $four_k_scale:" \
        "the window at $four_k_place, $four_k_size"
    shot="$out_dir/4k_main.png"
    dump="$out_dir/4k_main.json"
    rm -f -- "$shot" "$dump"
    DAWSOME_APP_ID=dawsome-test-4k DAWSOME_WINDOW_SYSTEM=x11 cargo run -q -p dawsome-app -- --theme graphite \
        \
        --panels browser,rack,playlist,piano-roll,mixer --window-position "$four_k_place" \
        --window-size "$four_k_size" --screenshot "$shot" --dump-layout "$dump" \
        --screenshot-after 2500 --quit-after 4000
    scripts/python.sh -I -B tests/scripts/layout_bounds.py "$dump"
fi
