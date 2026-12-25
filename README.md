# FutureAdd

*Ten pictures, hung one at a time, and a guitar that has to go through them.*

Audio Unit v2 for macOS 11 and later, and an AUv3 with a player of its own for macOS 13 and later. Apple Silicon and Intel.

![Talk, half way through a word](docs/screenshot.png)

## What is it, exactly?

Ten effects that lived in a guitar processor of the late 2000s, and were too good to be left there. Four ways of being somewhere else in pitch. Two resonances that part and meet, moved by a foot, a clock or a note. A light bulb. Two pairs of dice.

It is not an emulator. Nobody in here pretends to be the old machine. Its programs were read, understood and written again, and then the old ones and the new ones were given the same sound and subtracted from each other until very little was left. What that is worth, and where it stops, is most of this document: from [For whoever keeps it running](#for-whoever-keeps-it-running) on, it is written for the engineer who will.

If you only want to play, read the next four sections and close the file.

## Installing

| | |
|---|---|
| 1 | Unzip, open Terminal in that folder, run `bash install.sh` |
| 2 | Wait a minute. macOS examines the plug-in (`auval`), and the script says what it thought |
| 3 | Restart your DAW. Audio Units, Jardim Sonoro, FutureAdd |

The build is not notarised by Apple. The script takes the quarantine label off; without it macOS will tell you the file is damaged, which is its word for *unknown*.

**Version 0.1.0 was another plug-in under the same name**, a whole amplifier with ten machines. It has the same component code (`aufx FtAd JdSn`), so projects that used it will open this one, with its knobs where they are when it is new. If its app is still in Applications, move it to the Trash: a DAW that finds both may open the old one. The installer tells you.

## First light

1. Play something, one string at a time.
2. Touch the signs at the left, one after the other. The picture is what you hear: nothing in it moves unless something is sounding.
3. The name at the top opens the presets, sixty of them, six to an effect. The first of every six is the effect with its knobs where the original puts them.
4. Bend and Yawn want a foot. Automate **Treadle**, or map it to a pedal in your DAW.

## The window, explained

| Gesture | What it does |
|---|---|
| Touch a sign, or slide down the row | Another effect. Each remembers its own settings |
| Drag a control up or right | More. Shift for fine, double click for as it was |
| Rulers, ladders, keys, words | They go to where they are touched |
| The switch | Off lets the bare input through, to the bit |
| Half moon, top right | Paper, blue, night |
| Loudspeaker, top right | Mute |

The Audio Unit v2 has a window of 1080 × 680 and keeps it. The app and its AUv3 follow theirs, from 480 × 380 up, lying or standing.

![The ten](docs/ten.png)

| Effect | What it does | Controls |
|---|---|---|
| **Bend** | The pitch goes where the foot goes | Treadle; sixteen intervals from heel to toe, the last eight made to be heard with the dry sound; mix |
| **Shift** | Another you, up to two octaves away | Interval, mix |
| **Detune** | Another you, up to 24 cents away | Cents, level |
| **Harmony** | Another you, who knows the scale | Interval, key, six scales, mix |
| **Yawn** | Two resonances part and meet under a foot | Treadle, ring, size of the mouth |
| **Spiral** | The same two, turned by a clock that never turns back | Turns a second, ring, size |
| **Talk** | Every note you hit says *aye*, or *yeah* | Word, size, sense, seconds to say it and to unsay it |
| **Lamp** | Four filters around a light bulb | Rate, depth, chorus or vibrato, level |
| **Steps** | A narrow filter, thrown somewhere else by dice | Throws a second, how far up |
| **Chance** | The same dice, a sharper filter, and it slides there | Throws a second, how far up |

**Blend** goes from the bare input to the effect as a whole, **Out** is decibels after everything. All thirty-four parameters can be automated.

One effect at a time is not laziness. The original has one place for all ten of them, and they were never heard together. Two instances will do what it could not.

---

## For whoever keeps it running

### How sure are we?

In one sentence: **the code is certain to be the original's program; that we read the program rightly is very likely; what the box did before its converter and after it, nobody here knows.**

There are four links between a unit on somebody's floor and your loudspeakers, and they are not equally strong:

| | Link | How strong | Why |
|---|---|---|---|
| 1 | The program and its numbers are those of the box | **Certain** | They come from the maker's own update file. Bits are bits |
| 2 | We know what the instructions of its signal processor mean | **Very likely** | Nothing about that chip is published. The meanings were deduced. See below |
| 3 | What the knobs send | **Certain** | The box's other processor is an ordinary one with a public instruction set. It was run in emulation, every knob of the ten was turned, and what it sent was written down |
| 4 | This code does what the program does | **Certain at 44.1 kHz**, measured below | Both were given the same sound and subtracted |

No unit was ever on the bench. Nothing here has been compared with a recording of one. If you have the box, you can settle link 2 in an afternoon: [how](#if-you-ever-have-the-box).

**About link 2.** An instruction set read from the outside proves itself by making sense. This one does: all ten programs run from end to end without one unknown instruction; an octave up of 220 Hz comes out at 440.03 Hz with everything else 51 dB down, a fifth up at 329.65 Hz where 329.63 is right; the pitch detector reports exact multiples of the period; four filters that ought to be nearly all-passes are; the harmony is in the key it says. A wrong reading would have to be wrong in a way that still does all this. It has happened twice, both times a factor of two or a sign in an odd corner, and both were found because something else did not add up. If a third one is left, look for it there: a gain of 6 dB somewhere that few programs pass.

### Effect by effect

"Difference" is what is left after subtracting: the new against the old, both given the same guitar, chord, voice and drums, with every control thrown by dice, forty runs each, in decibels under the original's output. −60 is a thousandth, and lies under the music itself. A CD ends at −96.

| Effect | Best … worst | What the difference is | What could still be wrong |
|---|---|---|---|
| **Bend** | −148 … −134 | The last bit of 32-bit floats. The ear beside the tape is copied in whole numbers: fifteen of its inner values are the original's, bit for bit, at every sample of six test sounds. It splices where the original splices | Nothing we can think of, bar link 2 |
| **Shift** | −148 … −134 | The same | The same |
| **Detune** | −153 … −142 | The same | The same |
| **Harmony** | −150 … −138 | The same | How often the box looks up the note. Ours looks every 16 samples; the original whenever its other processor comes round, and we do not know how often that is. On a fast line the second voice may arrive a few milliseconds earlier here |
| **Yawn** | −123 … −104 | Rounding | Nothing we can think of |
| **Spiral** | −112 … −70 | The original's clock is cut to 28 bits, so ours runs away from it by some millionths: a quarter of a degree in a minute, at the speed it opens with | Nothing |
| **Talk** | −130 … −92 | Rounding. The original's meter has a fault above −6 dBFS, held off here: see *left out* | The sound, no. **How hard you have to hit, yes**: see line 1 below |
| **Lamp** | −99 … −74 | The original's rounding, and our parabola between ticks | Nothing we can think of |
| **Steps** | −101 … −88 | Rounding, after the first throw. During it the original's filter is still finding its numbers | Nothing |
| **Chance** | −57 … −32 | Not ours: the original's filter is so narrow and so low that cutting every sum to 28 bits adds a murmur, −75 to −87 dBFS, in the filter's own band and under its own sound. Done in whole numbers ours is the same bit for bit, murmur included. We left the murmur out | Whether you miss the murmur |

So, for the impatient:

* **Total confidence** (at 44.1 kHz, the effect by itself): intervals, cents, keys and scales; where a shifted note is spliced, and how; every filter; every range of every knob; the path of the words; the dice, throw by throw.
* **Good confidence, not proof**: that the chip did with those instructions what we say it did.
* **No confidence at all**: everything in the next list.

### Where not to trust it

In order of how much it could matter:

1. **Level into the box.** We take full scale of your DAW to be full scale of its converter. Where a guitar came to lie on that scale depended on an input stage that is not in any program. It matters for **Talk**, whose threshold is absolute (`Sense` 65% wants a peak 20 dB under full scale), and for nothing else you would notice. If somebody says *mine was more sensitive*, believe them, and change `LEVEL` in `src/dsp/mover.rs`, not the knob's law.
2. **What came after.** The effects were heard through that box's amplifier models, cabinets and output stage. None of that is here. The naked effect is brighter and drier than anybody remembers it.
3. **Other sample rates.** The original knows 44.1 kHz only. Everything is converted: filters keep their centre and their ring-out, times stay times. At 48 and 96 kHz seven octave bands from 90 Hz to 5.8 kHz agree with 44.1 kHz within 0.3 dB for the four pitch effects and 0.05 dB for the combs and the lamp (`the_rate_does_not_change_the_sound`). But splices fall at other samples, dice fall otherwise, and the treble that the heads of the tape lose by reading between samples (1.5 dB at 10 kHz on average at 44.1) is mostly back at 96. If you want the original's top end, work at 44.1.
4. **How knobs move.** The original walks to a new value in a straight line of 6 ms, and its knobs have 100 positions. Ours glide with a time constant of 4 ms and have no positions. A treadle moved quickly may differ in ways that nobody measured.
5. **Beginnings.** The original fades an effect in over 25 ms when it is chosen. Ours takes 8 ms, over the bare sound. Steps and Chance start with the same first throw.
6. **Which box.** The programs are from one firmware of one model. Its relatives have some of the same effects, and other numbers in places.

What is **ours alone**, and can be changed without asking anybody: Blend, Out, the on switch, mute, sleep, the fades between effects, the 2 ms in which a mouth changes its size (the original jumps, and clicks), the names, the presets other than the first of every six, and everything one can see.

What was **left out** on purpose:

- **Talk's balance**, which only panned.
- **Tap tempo and the box's own LFOs** on parameters. Your DAW has better ones.
- **An overflow in Talk's meter.** A downward peak above −6 dBFS reads as less than nothing for one sample. We gave both meters the same guitar, bass, voice, drums and chord, with peaks at −3 and −0.5 dBFS. With `Sense` between 65 and 90%, 1,957 of 1,983 words begin at the same sample; 25 come up to 2.2 ms later in the original, one is missing there and five are said once more. With `Sense` at 100% and something held, a voice or a bass, the original stammers where ours says one word: up to seven words more for every ten. It is a fault, and putting it in is three lines. The owner decides. (The comparison above holds it off, so that it measures the rest.)

### The machine

```
left  ─┬──────────────────── x dry ──(+)── left
       └─(+)─ x ½ ─ effect ─ x wet ─┬─┘
right ─┬──┘                         │
       └──────────────────── x dry ─(+)─── right
```

The effect is mono, as in the original; the dry sound is not. `dry` and `wet` already contain the effect's own mix, Blend, Out and the fade when effects change. Numbers may grow to 8.0, 18 dB over full scale, and stop there: so they do in the original.

| File | What it is |
|---|---|
| `src/dsp/engine.rs` | Which effect, how much, how to change without a click, when to sleep. `Controls` in, `View` out |
| `src/dsp/shifter.rs` | Bend, Shift, Detune, Harmony: a short tape, two heads, and an ear that finds the period |
| `src/dsp/harmony.rs` | From a period to an interval: tables of scales |
| `src/dsp/comb.rs` | Yawn, Spiral, Talk: a loop that turns what goes round it |
| `src/dsp/mover.rs` | Talk: when to speak, and how far the word has got |
| `src/dsp/lamp.rs` | Lamp: a bulb and four filters |
| `src/dsp/steps.rs` | Steps and Chance: dice and a band-pass |
| `src/dsp/golden.rs` | What the original programs answered to a test signal. The fidelity test reads this |
| `src/lib.rs` | The host's side of it: blocks, buses, mute |
| `src/params.rs`, `src/preset_files.rs` | Generated. Edit `tools/gen_params.py`, `tools/gen_presets.py` |
| `src/live.rs` | From the audio thread to the picture, without locks |
| `src/ui.rs`, `src/ui/` | The window: `plan` where things are, `art` the ten pictures, `shapes` the controls, `sheet` the presets |
| `src/hand.rs` | A guitar, a voice and a drummer made of arithmetic, for measuring |
| `src/bin/render.rs` | Offline ears: levels, speed, any setting on any file |

Every constant that came from the original stands in the code as the word it was, with a comment that says what it is in human units. [`docs/CIRCUIT.md`](docs/CIRCUIT.md) has the evidence for each, with a tag.

**The four that shift.** The sound is written on a tape and read by a head that runs at another speed. The head must jump now and then, and the art is where to: always by a whole number of periods, between 12.6 and 25 ms, so that both sides of the 8 ms cross-fade are the same wave. The period comes from [`Ear`]: it squeezes the sound, keeps the band from 120 to 960 Hz, evens the level, multiplies the wave by its own fall, keeps the last sixteen distances between peaks of either polarity, and looks for the shortest list of distances that repeats itself. Bend mixes the two *speeds* of its ends and not the two pitches, so half way to an octave is a fifth. Harmony waits another 17 ms so that it knows the note before it plays it. Chords confuse the ear. They always did.

**The three with a mouth.** `z[n] = in[n] + g · e^(jφ) · z[n − M]`: one complex loop, 4 to 53 samples long. It rings at multiples of 44100/M, and turning φ moves half of them up and half of them down: two resonances that part and meet, which is what a tongue does between *ah* and *ee*. Yawn puts φ under a foot, Spiral on a clock, Talk on a straight line that starts when a peak is louder than the last one.

**The lamp.** Four first-order filters whose coefficients are parabolas of the brightness, and the brightness a seventh-order curve of a rounded triangle. Somebody measured a box, or solved it, and kept the curves.

**The dice.** The original's own random generator, eighth power of what it throws: half of all throws land in the lowest two hundredths of the way. Steps goes from 720 Hz to 6.4 kHz with a Q of about 3 and jumps; Chance from 65 Hz to 3.9 kHz with a Q up to 68 and slides, 9 ms.

| Control | Law | Whose |
|---|---|---|
| Bend, Treadle | speed = heel + treadle × (toe − heel), speeds being 2^(semitones/12) | original |
| Mix of Bend, Shift, Harmony | dry = min(1, 2 − 2m), wet = min(1, 2m) | original |
| Detune, Level | wet = 0.485 × level, dry 1 | original |
| Yawn, Spiral: Ring | loop = 0.25 + 0.58 v, input = 1 − loop/2 | original |
| Size | M = size + 4 samples, 0 … 49; shown as the pitch where the resonances meet, 22050/M | law original, direction and display ours |
| Spiral, Turns | 0 … 4 Hz, evenly | original |
| Talk, Sense | threshold 0.298 × (1 − v) of full scale, over the last peak kept (84 ms) | original |
| Talk, Say and Unsay | 0.1 … 2 s, 0.1 … 5 s for the whole way | original |
| Lamp | 0.5 … 6.5 Hz; depth v^0.4 | original |
| Steps, Chance | 1 … 10 a second; reach 0.3 + 0.7 v, shown as the highest pitch it allows | law original, display ours |

### Processor and memory

One core of a 2.3 GHz Xeon, 48 kHz, blocks of 256, a guitar playing without a pause:

| | 0.1.0 | Written straight from the original | Now |
|---|---|---|---|
| Bend, Shift, Detune, Harmony | | 687 × real time | **705 … 751 ×** |
| Yawn, Spiral | | 1055 | **1640 … 1740** |
| Talk | | 851 | **1470** |
| Lamp | | 691 | **1530** |
| Steps | | 283 | **2760** |
| Chance | | 274 | **1700** |
| All presets, mean and slowest | 79 and 52 | | **1130 and 704** |
| Silence | | | **10,000** |
| Memory of the sound, an instance | 1,640 KB | | **27 KB** |
| Pictures a second while nothing sounds | 60 | | **0.5** |

So the worst of them takes 0.14% of a core, and an idle one nothing you can find. The window costs more than the sound: on GitHub's virtual Mac, open and moving, 6 to 18% of a core with the test host included, and 2% in silence. Closed, it costs nothing.

What was done, and why it is allowed:

- **Ticks.** Controls are looked at every 16 samples and gains go in straight lines between. The lamp's filters follow a parabola through three points of every tick, at worst 74 dB under working them out every sample.
- **Tables where a filter jumps.** At other rates the band-pass of Steps and Chance is moved once, at 65 places, instead of at every sample.
- **Thiran all-passes only where a length is not whole.** At 44.1 kHz it is, and they are not asked.
- **Sleep.** After half a second in which nothing came in (−100 dBFS), nothing came out (−110) and no word was being said, the engine copies zeros and lets only its clocks go on. They are where they should be when it wakes.
- **Tiny numbers are flushed to zero.** A small mouth that closes in silence costs six times more otherwise. The guard is inside `Engine::process`.
- **The window is painted when there is something new to see.** The framework takes *paint me in 60 ms* for *paint me now* and paints sixty times a second for ever. A thread that only compares two counters asks instead (`Watch` in `src/ui.rs`).

What was **not** done: the ear of the shifter could be faster in floating point. It was tried. It took 99 of 100 of the original's decisions, and the hundredth is a splice in another place.

### Things that bite

- **Do not make `Ear` pretty.** Whole numbers, cut downwards, clipped where they are clipped. Every `>> 28` is there because it is there.
- **Do not improve the heads.** Reading in a straight line between two samples loses treble. That is the sound.
- **The table of Harmony is 12 cents flat**, so a note in tune gets an eighth of its neighbour's interval. That too is the original's.
- **The tape is written while other effects play** (`Shifter::record`). Without it, choosing Shift in the middle of a note is a click.
- **Something that begins in the middle of a wave gets it slowly** (`Engine::entry`). Narrow filters turn an edge into a note.
- **`golden.rs` is for 44.1 kHz.** At any other rate there is nothing to be the same as.
- **Never call `request_repaint_after`** in the window. See above.
- **The Audio Unit v2 cannot be resized**, whatever the editor says it can do. The framework pins it, because hosts disagree about how it is done. A host that makes its own window smaller cuts the picture.
- **A parameter's id is made of its field name.** Rename one and every project forgets it. Add as many as you like.
- **The same component code as 0.1.0.** On purpose, and it will surprise somebody.

### Changing something

```bash
cargo test --release --lib --no-default-features --features rt-paranoid   # everything, a quarter of a minute
cargo test --release --lib the_speed -- --ignored --nocapture             # times faster than time
cargo test --release --lib what_a_picture_costs -- --ignored --nocapture  # milliseconds and vertices
cargo test --release --lib pictures -- --ignored                          # look at every one in target/sizes
```

| If you touch | Look at |
|---|---|
| anything in `src/dsp` | `it_answers_as_the_original_programs_did` first. If it fails, you have changed the sound of the original. That may be what you want: then say so in `docs/CIRCUIT.md`, because the next person will think it is a fault |
| ticks, blocks, sleep | `block_size_changes_nothing` (bit for bit, blocks of 1 to 2048), `it_sleeps_and_wakes` |
| fades and glides | `nothing_clicks_when_it_is_changed`: 100 changes of effect and 50 of controls, no kink larger than a hundredth |
| a control | `tools/gen_params.py`, then `EFFECTS` in `src/ui.rs`. A test complains if it is on no panel, or on two |
| a preset | `tools/gen_presets.py`, twice, with `futureadd-render presets` between: levels are measured, not guessed |
| the window | Somebody with a mouse sits in `src/ui.rs`: signs, controls, sheet and switches are touched at four sizes of window |

To compare a setting with something you have on tape:

```bash
futureadd-render raw in.f64 out.f64 44100 256 effect=6 talk_word=1 talk_size=20 talk_sense=0.65
```

Stereo pairs of 64-bit floats, in and out; the names and units are those of `src/params.rs`.

The bench itself (the interpreter of the original's instructions, the emulation of its other processor, the campaign and the script that writes `golden.rs`) is not in this repository, which is public. It is useless without files that are not ours to publish. Ask the owner.

### If you ever have the box

An afternoon settles what is deduced here. Amplifier, cabinet and everything else off, one effect on, its knobs written down. If it streams over USB, use that: no converter is then in the way, and the comparison can go all the way down.

| Play | Into | It tells you |
|---|---|---|
| A sine of 1 kHz, −60 to 0 dBFS in steps | any effect, mix dry | where full scale is. **Do this first** |
| One click a second | Yawn, treadle at 0, 50, 100 | lengths of the loop, loop gain, the sign of the turn |
| White noise, a minute | Lamp at its slowest, vibrato | the four filters and the curve of the bulb |
| White noise, a minute | Chance at one a second | the dice. The places should be the ones in `steps.rs`, in that order |
| A saw-tooth at 110 Hz | Shift +7, mix wet | where it splices, and the length of the cross-fade |
| Notes, 3 dB louder each time | Talk, sense 65 | the threshold, and with it line 1 of the list above |

Then `futureadd-render raw` with the same file, subtract, and please write down what you find.

### Open

`ROADMAP.md` has the list. The three that matter: nobody has compared it with the real thing; it is signed by nobody Apple knows; and it has been measured far more than it has been listened to.

## Questions occasionally asked

**Does it add latency?** None that is reported. The dry sound is not late. The shifted one is 0.2 to 25 ms behind, always moving, because that is how it is made; Harmony 17 ms more.

**Why does it warble on chords?** Because there is one tape and several periods. Play one note, or call it a feature.

**Is there an iPad version?** No.

**Is this the pedal from that record?** It is a pedal from a floor. What was on the record is between them and their engineer.

## Building from source

```bash
./apple/cross/build-au2.sh                # the Audio Unit v2, on Linux, with no Apple SDK
./apple/build-macos.sh --install          # the app and its AUv3, on a Mac with the Command Line Tools
python3 tools/gen_params.py               # the one list of controls
python3 tools/gen_presets.py              # the presets
```

GitHub builds both after every push, installs them on a Mac, and has `auval` and a small host in Swift try them. The host also opens the window of the Audio Unit v2, plays through it and photographs all ten effects: the pictures are the artifact `look` of every run.

## Licence

MIT. The typeface is Jost*, under the SIL Open Font License. Not affiliated with any maker of guitar equipment. The programs of the original are its maker's and are not here; what they do has been described again in our own code.
