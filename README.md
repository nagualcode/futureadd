# FutureAdd

*Eleven figures on a wall, and one line drawn through ten of them.*

AUv3 effect and player for macOS 13 and later, and an Audio Unit v2 for macOS 11 and later. Apple Silicon and Intel.

![The wall, on paper](docs/screenshot.png)

## What is it, exactly?

A picture you can plug a guitar into. Also a keyboard, a voice, or anything else that has been sounding a little too much like itself.

Each figure is a machine: an eye that is a wah, a sun that is an amplifier, a set of arches that is a room. The line that runs through them is the sound, drawn as it happens: what goes in at the left, what comes out at the right, and in between a little of each. Nothing on the wall moves unless something is being heard. It is a modest sort of modernism.

There are twelve amplifiers, eleven cabinets and a plug, eight boxes for the floor, ten ways of not standing still, five delays, five rooms, and seventy-two presets that know a good deal about pop music and are trying not to show it.

## Hanging it

| | |
|---|---|
| 1 | Unzip, open Terminal in that folder, run `bash install.sh` |
| 2 | Open FutureAdd once. This is how macOS learns there is a plug-in inside |
| 3 | Restart your DAW. Audio Units, Jardim Sonoro, FutureAdd |

The build is not notarised by Apple, so macOS will be suspicious of it if you skip the script. The script takes the quarantine label off and puts the app in Applications. `uninstall.sh` leaves a pale rectangle.

In Ableton Live, turn on **Audio Units v3** in Settings, Plug-Ins.

## First light, in five minutes

1. Open the app. If the only microphone is the one next to the loudspeaker it starts **muted**, because an amplifier turned up would howl. The square at the top right gives you the sound back.
2. Choose the interface, and the channel the guitar is in, from the **Audio** menu.
3. Touch the name at the top. That is the presets, all of them on one sheet.
4. Touch the red sun. Its controls come out below. Now drag the sun itself, upwards.
5. Touch the small dot beside a name to take that figure off the wall. It leaves its outline.

## The wall, explained

| Gesture | What it does |
|---|---|
| Touch a figure | Its controls come out below |
| Drag it up or down | The thing it does most: gain, depth, mix |
| Touch the dot by its name, or double click the figure | On the wall, off the wall |
| Drag a disc | Turn it. Shift for fine, double click for as it was |
| The half moon, top right | Paper, blue, night |
| The square, top right | Silence, at once |

| Figure | Machine | Controls |
|---|---|---|
| Two posts | **Gate** | Threshold, release |
| The eye | **Wah** | Three kinds. Pedal is the foot, Touch is how hard you play |
| The egg | **Squeeze** | Sustain, attack, tone, level |
| The star | **Stomp** | Boost, Screamer, Crunch, Rodent, Fuzz, Big Fuzz, Octave Up, Crusher |
| The sun | **Amp** | Velvet, Porcelain, Chrome, Bell, Marigold, Brass, Ember, Honey, Magma, Obsidian, Paper, Glass |
| Discs in squares | **Cabinet** | As many discs as speakers. Mic goes from the middle to the edge |
| Three columns | **EQ** | Bass, a middle that can be moved, treble |
| Three waves | **Motion** | Chorus, Ensemble, Flanger, Phaser, Tremolo, Vibrato, Rotary, Auto-Pan, Detune, Octaver, before or after the amp |
| The shrinking discs | **Delay** | Digital, Analog, Tape, Ping-Pong, Lo-Fi, free or in time |
| The arches | **Reverb** | Room, Hall, Plate, Spring, Bloom |
| The moon | **Tide** | A slow hand on one of the others. A thread shows which |

All sixty parameters can be automated.

## The presets

| Family | For |
|---|---|
| Sixties and Seventies | Springs, tremolo, fuzz in its Sunday clothes |
| Disco and Funk | Wrists |
| Eighties | Chorus. Then more chorus |
| Guitars of the Nineties | Quiet, loud, quiet |
| Dream and Indie | Fog |
| Pop of Today | Wide, tight, over in a bar |
| Brasil and Latin | Guitarrada, trio on a lorry, 1968, a window by the sea |
| Voices | Leads, doubles, telephones, angels |
| Keys | Tines, drawbars, pads, a basement |

They are evened out by measured loudness, so changing one for another does not change your mind for you.

## Observations

- **Shimmer without a cathedral.** Reverb on Bloom, decay under three seconds, Squeeze before it.
- **The pump.** Tide on Volume, triangle, two hertz at 120. Nudge the rate until it bows with the kick.
- **Bigger than you are.** Motion on Detune after the amp, Width past 120%.
- **A record of a record.** Amp on Paper, Cabinet on Radio, Vibrato at half a hertz.

## Questions occasionally asked

**Is it a model of something?** It is a picture of something. Each block is modelled from its parts; none of it is a recording.

**Does it add latency?** Sixteen samples, and it says so to the host.

**Why does it look like that?** Because knobs in rows make people play in rows.

## Building from source

```bash
cargo test --release --lib --no-default-features --features rt-paranoid
./apple/build-macos.sh --install          # needs a Mac and the Command Line Tools
./apple/cross/build-au2.sh                # the Audio Unit v2, on Linux, with no Apple SDK
python3 tools/gen_params.py               # the one list of controls
python3 tools/gen_presets.py              # the presets
```

`docs/CIRCUIT.md` is the engineering record, `ROADMAP.md` is what is missing.

## Licence

MIT. The typeface is Jost*, under the SIL Open Font License. Not affiliated with any maker of guitar equipment, nor with any painter.
