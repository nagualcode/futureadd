#!/usr/bin/env python3
"""The factory presets: writes factory/<Category>/*.preset and src/preset_files.rs.

    python3 tools/gen_presets.py              # files, output at 0 dB
    futureadd-render presets > /tmp/m.tsv     # what each of them measures
    python3 tools/gen_presets.py /tmp/m.tsv   # files again, levels evened

A preset says only what differs from the plug-in as it opens.
"""
import shutil
import sys
import unicodedata
import uuid
from pathlib import Path

ROOT = Path(__file__).parent.parent
STOMP = "Boost Screamer Crunch Rodent Fuzz BigFuzz OctaveUp Crusher".split()
AMP = "Velvet Porcelain Chrome Bell Marigold Brass Ember Honey Magma Obsidian Paper Glass".split()
CAB = "Small Open12 Bell12 Open2 Bell2 Jazz2 Tweed4 Green4 Vintage4 Deep4 Radio Direct".split()
MOTION = "Chorus Ensemble Flanger Phaser Tremolo Vibrato Rotary AutoPan Detune Octaver".split()
DELAY = "Digital Analog Tape PingPong LoFi".split()
SYNC = "Free 1/2 1/4. 1/4 1/8. 1/8 1/8T 1/16".split()
REVERB = "Room Hall Plate Spring Bloom".split()
TIDE = "Off Wah Gain Mid Motion Delay Reverb Volume".split()
WAVE = "Sine Triangle Square Random".split()


def amp(name, gain, b=.5, m=.5, t=.5, p=.4, cab=None, mic=.35):
    d = dict(amp_type=AMP.index(name), amp_gain=gain, amp_bass=b, amp_mid=m, amp_treble=t, amp_presence=p)
    if cab:
        d.update(cab_type=CAB.index(cab), cab_mic=mic)
    return d


def line(cab="Direct", mic=.35):
    """No amplifier: straight to the desk."""
    return dict(amp_on=0, cab_type=CAB.index(cab), cab_mic=mic)


def sqz(s, attack=8, tone=.5):
    return dict(comp_on=1, comp_sustain=s, comp_attack=attack, comp_tone=tone)


def box(name, gain, tone=.5, level=0):
    return dict(stomp_on=1, stomp_type=STOMP.index(name), stomp_gain=gain, stomp_tone=tone, stomp_level=level)


def wah(kind, pedal, touch):
    return dict(wah_on=1, wah_type="Cry Vowel Deep".split().index(kind), wah_pedal=pedal, wah_touch=touch)


def gate(t, r=90):
    return dict(gate_on=1, gate_threshold=t, gate_release=r)


def eq(b=0, m=0, f=800, t=0):
    return dict(eq_on=1, eq_bass=b, eq_mid=m, eq_mid_freq=f, eq_treble=t)


def mv(name, rate, depth, colour=.3, mix=.5, pre=0):
    return dict(motion_on=1, motion_type=MOTION.index(name), motion_rate=rate, motion_depth=depth, motion_colour=colour, motion_mix=mix, motion_pre=pre)


def dly(name, time, fb=.3, mix=.25, tone=.6, duck=0):
    d = dict(delay_on=1, delay_type=DELAY.index(name), delay_feedback=fb, delay_mix=mix, delay_tone=tone, delay_duck=duck)
    d.update(dict(delay_sync=SYNC.index(time)) if isinstance(time, str) else dict(delay_time=time))
    return d


def rev(name, decay, mix, damp=.45, pre=12):
    return dict(reverb_type=REVERB.index(name), reverb_decay=decay, reverb_mix=mix, reverb_damp=damp, reverb_predelay=pre)


def dry():
    return dict(reverb_on=0)


def tide(to, rate, depth, wave="Sine"):
    return dict(tide_target=TIDE.index(to), tide_wave=WAVE.index(wave), tide_rate=rate, tide_depth=depth)


def wide(x):
    return dict(width=x)


P = {
 "Sixties and Seventies": [
  ("Beach Towel", "Clean, wet and sunburnt. Pick near the bridge.", amp("Porcelain", .3, .4, .4, .7, .5, "Open2"), mv("Tremolo", 5.2, .35, .1, 1), rev("Spring", 2.6, .42)),
  ("Two Minutes Forty", "A single from the days when they had to be short.", sqz(.55, 14, .65), amp("Bell", .28, .35, .5, .65, .5, "Bell2"), rev("Plate", 1.4, .22)),
  ("Paisley Shirt", "The verse goes round, and so does the room.", amp("Bell", .4, .4, .5, .6, .4, "Bell2"), mv("Rotary", 1.1, .8, .5, 1), dly("Tape", 310, .3, .2, .5), rev("Room", .8, .2)),
  ("Colour Television", "Fuzz with its Sunday clothes on.", box("Fuzz", .55, .5), amp("Marigold", .3, .5, .6, .5, .4, "Green4"), rev("Plate", 1.2, .15)),
  ("Roller Rink", "Twelve strings, or a good story about them.", sqz(.6, 10, .7), amp("Bell", .2, .35, .45, .75, .6, "Bell12"), mv("Detune", 1, .35, .8, .5), rev("Hall", 1.6, .2)),
  ("Soft Rock Radio", "FM, long wave of the arm, nobody in a hurry.", sqz(.5, 20), amp("Porcelain", .35, .5, .5, .5, .4, "Open12"), mv("Phaser", .35, .55, .25, .5), rev("Plate", 1.8, .24)),
  ("Glitter Boots", "Stamp twice, clap once.", box("Crunch", .45, .55), amp("Marigold", .55, .5, .7, .6, .5, "Vintage4"), dly("Tape", 95, .1, .3, .6), rev("Room", .6, .2)),
  ("Slow Dance", "The last song at the school ball.", amp("Velvet", .35, .5, .5, .5, .3, "Small"), mv("Tremolo", 3.4, .5, 0, 1), rev("Spring", 3.2, .35)),
 ],
 "Disco and Funk": [
  ("Mirror Ball", "Sixteenth notes, all wrist.", sqz(.65, 12, .7), amp("Chrome", .4, .35, .4, .7, .6, "Jazz2"), mv("Phaser", .5, .6, .3, .45), rev("Plate", 1.1, .16)),
  ("Quack", "It says what you pick.", wah("Cry", .1, .85), sqz(.5, 6), amp("Porcelain", .3, .5, .5, .6, .4, "Open2"), rev("Room", .5, .12)),
  ("Night Bus Funk", "Muted strings, streetlights at regular intervals.", sqz(.7, 9, .6), amp("Chrome", .35, .4, .35, .65, .5, "Direct"), mv("Chorus", .6, .4, .4, .35), dly("PingPong", "1/8.", .2, .18), dry()),
  ("Elastic", "Envelope low down, for bass lines and bad ideas.", wah("Deep", .05, .9), sqz(.6, 5), amp("Porcelain", .35, .65, .5, .4, .3, "Tweed4"), rev("Room", .4, .08)),
  ("Champagne Strings", "Three of you, moving together.", sqz(.6, 10, .65), amp("Chrome", .3, .4, .45, .65, .6, "Jazz2"), mv("Ensemble", .5, .55, .6, .6), rev("Hall", 1.8, .22)),
  ("White Trousers", "Clean enough to eat off.", sqz(.75, 16, .7), amp("Glass", .5, .4, .5, .6, .5, "Direct"), mv("Chorus", .4, .35, .5, .3), rev("Room", .5, .12)),
  ("Talk to Me", "A mouth where the amplifier was.", wah("Vowel", .15, .75), sqz(.6, 6), box("Screamer", .35, .5), amp("Ember", .35, .5, .5, .5, .4, "Open12"), rev("Plate", .9, .14)),
  ("Extended Mix", "Eight minutes, and the break is in the middle.", sqz(.6, 10, .6), amp("Chrome", .4, .4, .4, .65, .5, "Jazz2"), mv("Flanger", .12, .8, .55, .5), dly("Digital", "1/8", .3, .2), rev("Plate", 1.2, .15)),
 ],
 "Eighties": [
  ("Shoulder Pads", "Compressed, doubled, polished, sold.", sqz(.7, 12, .7), amp("Glass", .55, .45, .4, .65, .6, "Direct"), mv("Chorus", .55, .7, .6, .6), dly("Digital", 360, .3, .2, .7), rev("Hall", 2.4, .25)),
  ("Neon Rain", "The city at two in the morning, from a taxi.", sqz(.5), amp("Chrome", .35, .4, .45, .6, .5, "Jazz2"), mv("Chorus", .35, .75, .5, .6), dly("PingPong", "1/8.", .42, .3, .65), rev("Plate", 3.0, .28)),
  ("Power Ballad", "Second chorus, key change, wind machine.", gate(-62), amp("Brass", .7, .5, .55, .6, .5, "Vintage4"), mv("Detune", 1, .45, .6, .45), dly("Digital", 420, .32, .24, .55), rev("Hall", 3.0, .26)),
  ("Video Star", "Flange on everything, because it was there.", sqz(.6, 8, .6), amp("Chrome", .4, .4, .45, .65, .5, "Jazz2"), mv("Flanger", .22, .75, .5, .5), rev("Plate", 1.8, .22)),
  ("Gated Community", "The room is enormous and closes at once.", gate(-38, 45), amp("Brass", .5, .5, .5, .6, .5, "Green4"), rev("Plate", 1.2, .55, .2, 0), eq(2, 0, 800, 2)),
  ("City Lights at Six", "Smooth, expensive, slightly in love.", sqz(.6, 14, .6), amp("Chrome", .45, .5, .5, .55, .5, "Jazz2"), mv("Chorus", .8, .5, .5, .5), dly("Analog", 290, .25, .18), rev("Plate", 1.7, .2)),
  ("Cold Wave", "Black coat, grey sky, one note at a time.", amp("Chrome", .35, .3, .5, .7, .6, "Jazz2"), mv("Flanger", .18, .5, .35, .5), dly("Analog", "1/8", .45, .3, .5), rev("Hall", 3.4, .32)),
  ("Synth Duo", "One of them never moves.", sqz(.7, 4, .6), line(), mv("Ensemble", .7, .6, .7, .65), dly("PingPong", "1/16", .35, .22), rev("Hall", 2.2, .24)),
 ],
 "Guitars of the Nineties": [
  ("Anthem in E", "Everybody knows the words.", box("Screamer", .3, .55), amp("Bell", .6, .5, .6, .6, .5, "Bell2"), rev("Plate", 1.2, .16)),
  ("Quiet Loud Quiet", "This is the loud.", box("BigFuzz", .6, .5), amp("Marigold", .4, .5, .5, .55, .4, "Vintage4"), rev("Room", .7, .14)),
  ("Quiet Loud Quiet Quiet", "And this is the other one.", amp("Chrome", .3, .5, .4, .5, .3, "Jazz2"), mv("Chorus", 1.1, .7, .4, .6), rev("Room", 1.0, .2)),
  ("Three Chord Summer", "Fast, tight, and the van is outside.", gate(-52, 60), box("Screamer", .15, .6, 4), amp("Magma", .35, .5, .55, .6, .5, "Vintage4"), wide(1.1), dry()),
  ("Tambourine Band", "Shimmer, stagger, sunglasses indoors.", amp("Bell", .5, .45, .5, .65, .5, "Bell2"), mv("Tremolo", 6.0, .55, .3, 1), dly("Tape", "1/4", .3, .22), rev("Hall", 2.0, .22)),
  ("Cassette Single", "Side B, recorded over something else.", box("Rodent", .4, .45), amp("Ember", .4, .5, .55, .5, .4, "Tweed4"), eq(-2, 2, 900, -4), mv("Vibrato", .8, .15, .2, 1), rev("Room", .6, .15)),
  ("Bridge Pickup", "A clean arpeggio with something on its mind.", sqz(.45, 12), amp("Porcelain", .35, .45, .45, .65, .5, "Open2"), mv("Chorus", .5, .45, .5, .4), dly("Analog", 340, .3, .2), rev("Plate", 1.8, .2)),
  ("Trip to the Shops", "Dust, vinyl, a loop, rain.", amp("Paper", .3, .5, .5, .45, .3, "Radio"), mv("Vibrato", .5, .25, .2, 1), dly("LoFi", "1/4", .4, .28, .5), rev("Plate", 1.6, .24)),
 ],
 "Dream and Indie": [
  ("Cathedral of Fog", "Play less. No, less than that.", box("Boost", .3, .5), amp("Bell", .4, .4, .5, .55, .4, "Bell2"), mv("Ensemble", .3, .6, .4, .5), dly("Tape", "1/4.", .5, .35, .45), rev("Bloom", 7.0, .5, .5, 30)),
  ("Glide", "The arm of the guitar never sits still.", box("BigFuzz", .45, .55, -3), amp("Porcelain", .35, .5, .5, .5, .4, "Open2"), mv("Vibrato", .9, .5, .4, 1), rev("Plate", 3.2, .42, .4, 0)),
  ("Bedroom Window", "Recorded quietly, on account of the neighbours.", sqz(.5, 10, .4), amp("Velvet", .25, .5, .5, .45, .3, "Small", .5), mv("Vibrato", .7, .22, .2, 1), dly("LoFi", 330, .3, .22, .5), rev("Spring", 1.8, .2)),
  ("Swimming Pool, Night", "Lit from below.", sqz(.5), amp("Chrome", .3, .45, .45, .55, .4, "Jazz2"), mv("Chorus", .25, .9, .4, .65), dly("PingPong", "1/8.", .5, .32, .45), rev("Hall", 5.0, .4)),
  ("Polaroid", "It fades while you hold it.", amp("Ember", .3, .5, .5, .45, .3, "Tweed4", .5), mv("Tremolo", 4.2, .4, 0, 1), dly("Tape", 420, .4, .28, .4), rev("Spring", 3.0, .3), eq(0, 1, 700, -3)),
  ("Festival, Third Stage", "Four in the afternoon, dust, a friend waving.", box("Screamer", .3, .5), amp("Bell", .45, .45, .55, .6, .5, "Bell2"), dly("Analog", "1/8.", .4, .28, .6), rev("Plate", 2.2, .24)),
  ("Northern Lights", "An octave above, and another above that.", sqz(.6, 20), amp("Chrome", .25, .4, .4, .55, .4, "Direct"), dly("PingPong", "1/4", .45, .3, .5), rev("Bloom", 12.0, .6, .4, 40)),
  ("Letters Unsent", "Swells and goes, like a tide.", sqz(.5), amp("Velvet", .3, .5, .5, .45, .3, "Open12"), tide("Volume", .22, .6), dly("Tape", 500, .5, .38, .45), rev("Hall", 6.0, .45)),
 ],
 "Pop of Today": [
  ("Chorus Drop", "Tight, wide and over in a bar.", gate(-48, 50), sqz(.6, 5), box("Crunch", .5, .6), amp("Obsidian", .3, .55, .5, .6, .5, "Deep4"), mv("Detune", 1, .5, .8, .5), wide(1.4), dry()),
  ("Side Chain", "It bows to a kick drum that is not there.", sqz(.6, 6), amp("Glass", .5, .5, .5, .55, .5, "Direct"), mv("Ensemble", .4, .5, .6, .5), tide("Volume", 2.0, .9, "Triangle"), rev("Plate", 2.2, .28)),
  ("Pastel Trap", "Nylon, sadness, a hundred and forty.", sqz(.5, 9, .45), amp("Glass", .45, .5, .45, .5, .4, "Direct"), dly("PingPong", "1/8.", .35, .25, .45), rev("Hall", 3.5, .35, .6), eq(0, -2, 500, -2)),
  ("Glitch Candy", "Sweet, and bad for the teeth.", box("Crusher", .4, .8), line(), mv("Detune", 1, .7, .9, .6), dly("Digital", "1/16", .35, .25), rev("Plate", 1.0, .18), wide(1.5)),
  ("Idol Group", "Nine people, one guitar, no mistakes.", sqz(.75, 10, .75), amp("Glass", .6, .4, .45, .7, .6, "Direct"), mv("Chorus", .7, .45, .7, .4), dly("Digital", "1/8", .22, .16), rev("Plate", 1.4, .2), wide(1.3)),
  ("Tropical House", "A marimba could do this. It is not here.", sqz(.6, 8), amp("Chrome", .3, .5, .45, .55, .4, "Jazz2"), dly("PingPong", "1/8.", .45, .32, .6), rev("Hall", 2.6, .3), eq(-3, 0, 800, 1)),
  ("Retrograde", "Now, pretending to be then.", sqz(.6, 10, .6), amp("Chrome", .4, .45, .45, .6, .5, "Jazz2"), mv("Ensemble", .8, .5, .5, .5), dly("Tape", "1/8", .3, .2), rev("Plate", 1.8, .22)),
  ("Eleven Billion Streams", "Four chords. You know which.", sqz(.65, 14, .55), amp("Glass", .4, .5, .4, .55, .5, "Direct"), rev("Room", .7, .16), eq(1, -1, 400, 2)),
 ],
 "Brasil and Latin": [
  ("Guitarrada", "Belém, a boat, a dance floor on the boat.", sqz(.5, 8, .65), amp("Chrome", .45, .35, .5, .75, .6, "Jazz2"), dly("Tape", 180, .25, .25, .7), rev("Spring", 1.8, .24)),
  ("Trio in February", "Loud, high, fast, and on top of a lorry.", sqz(.6, 5), box("Screamer", .5, .65), amp("Brass", .55, .4, .7, .65, .5, "Green4"), mv("Chorus", .8, .3, .5, .25), dly("Analog", 210, .2, .2), rev("Plate", 1.0, .14)),
  ("Tropical Fuzz", "1968. The jury was not amused.", box("Fuzz", .7, .6), amp("Bell", .4, .4, .6, .6, .5, "Bell12"), mv("Tremolo", 5.5, .25, 0, 1), rev("Spring", 1.6, .22)),
  ("Apartment by the Sea", "Nylon, low voice, window open.", sqz(.35, 20, .45), amp("Glass", .35, .55, .5, .4, .3, "Direct"), rev("Room", .9, .18, .6), eq(1, 0, 800, -3)),
  ("Sertão Ballad", "Hat off for the second verse.", sqz(.55, 14, .6), amp("Porcelain", .35, .5, .5, .6, .4, "Open2"), mv("Detune", 1, .2, .6, .35), dly("Analog", 380, .28, .2), rev("Hall", 2.4, .24)),
  ("Bachata Corner", "Bright, round, one hip at a time.", sqz(.6, 6, .7), amp("Glass", .55, .35, .45, .7, .6, "Direct"), mv("Chorus", .9, .4, .6, .4), dly("Digital", 240, .22, .18), rev("Plate", 1.5, .2)),
  ("Reggae on the Sand", "The up of it. Leave the down to somebody else.", sqz(.5, 7), amp("Porcelain", .3, .35, .45, .65, .4, "Open12"), dly("Tape", "1/8T", .45, .28, .4, .3), rev("Spring", 1.8, .26)),
  ("Baile", "A telephone, a wall of speakers, a hill.", box("Crusher", .3, .6), amp("Paper", .45, .5, .6, .5, .4, "Radio"), dly("LoFi", "1/16", .4, .25), dry(), eq(3, 2, 1200, 0)),
 ],
 "Voices": [
  ("Lead, Finished", "Compressed, brightened and put in a good room.", sqz(.55, 6, .6), line(), eq(-2, -1.5, 350, 3), dly("Digital", "1/8", .15, .1, .5, .5), rev("Plate", 1.8, .2, .4, 30)),
  ("Double Track", "Twice, and slightly differently.", sqz(.5, 6), line(), mv("Detune", 1, .3, .7, .5), dly("Tape", 85, .05, .3, .6), rev("Room", .6, .12)),
  ("Telephone Verse", "Calling from the first verse.", sqz(.7, 3), box("Screamer", .25, .6), line("Radio"), rev("Room", .4, .06)),
  ("Backing Angels", "Behind you, on a riser.", sqz(.65, 5, .6), line(), mv("Ensemble", .35, .7, .8, .7), rev("Hall", 3.8, .42, .35, 20), wide(1.5), eq(-4, 0, 800, 3)),
  ("Megaphone", "To whom it may concern.", sqz(.7, 2), amp("Paper", .55, .4, .6, .5, .4, "Radio"), rev("Room", .7, .16)),
  ("Dub the Last Word", "Say it once. It will say it again.", sqz(.5, 6), line(), dly("Tape", "1/4.", .72, .4, .35, .4), rev("Spring", 2.4, .22), eq(-2, 0, 800, 0)),
  ("Small Robot", "Has learned to sing and would like a word.", sqz(.6, 4), box("Crusher", .35, .6), line(), mv("Flanger", .08, .25, .8, .6), rev("Plate", 1.0, .16)),
  ("Halo", "The note, and the note's ghost above it.", sqz(.55, 8, .55), line(), dly("PingPong", "1/8.", .35, .18, .5, .5), rev("Bloom", 6.0, .4, .45, 40)),
 ],
 "Keys": [
  ("Suitcase", "Tines, tremolo, brown carpet.", amp("Porcelain", .35, .5, .5, .55, .4, "Open2"), mv("AutoPan", 4.6, .7, .1, 1), rev("Room", .8, .16)),
  ("Drawbars", "It turns, so you do not have to.", box("Boost", .4, .5), amp("Velvet", .4, .5, .5, .5, .3, "Open12"), mv("Rotary", 6.4, .9, .5, 1), rev("Spring", 1.6, .18)),
  ("Chapel Speed", "The same, in the slow hymn.", box("Boost", .3, .5), amp("Velvet", .35, .5, .5, .5, .3, "Open12"), mv("Rotary", .8, 1, .4, 1), rev("Hall", 2.8, .28)),
  ("Pad Ocean", "Hold a chord and go for coffee.", sqz(.4, 30), line(), mv("Ensemble", .2, .8, .5, .7), dly("PingPong", "1/4.", .55, .3, .4), rev("Bloom", 14.0, .55, .5, 20)),
  ("Lo-Fi Study", "Beats to do the reading to.", amp("Paper", .15, .5, .5, .4, .2, "Small", .6), mv("Vibrato", .6, .3, .2, 1), dly("LoFi", "1/4", .3, .2, .5), rev("Room", .7, .14), eq(1, 0, 800, -5)),
  ("Phase One", "A chord with a slow handclap inside.", amp("Porcelain", .3, .5, .45, .55, .4, "Direct"), mv("Phaser", .28, .8, .5, .5), rev("Plate", 1.6, .2)),
  ("Sub Basement", "The octave below, for one finger.", sqz(.5, 10), box("Screamer", .3, .4), line("Deep4"), mv("Octaver", 1, .1, .4, .55, 1), dry()),
  ("Rave Reunion", "Same warehouse, better chairs.", box("Crunch", .5, .6), line(), mv("Flanger", .15, .7, .6, .5), dly("Digital", "1/8.", .4, .3), rev("Hall", 2.8, .28), wide(1.4)),
 ],
}

TARGET = -20.0


def main():
    # Name -> loudness and peak, measured with the output at 0 dB.
    seen = {}
    if len(sys.argv) > 1:
        for l in open(sys.argv[1], encoding="utf-8").read().splitlines()[1:]:
            n, _, lufs, peak, *_ = l.split("\t")
            seen[n] = (float(lufs), float(peak))
    out = ROOT / "factory"
    shutil.rmtree(out, ignore_errors=True)
    files = []
    for cat, items in P.items():
        for name, comment, *parts in items:
            v = {k: x for part in parts for k, x in part.items()}
            if name in seen:
                lufs, peak = seen[name]
                # As loud as its neighbours, unless a peak objects.
                g = min(TARGET - lufs, -1.5 - peak)
                if abs(g) >= .1:
                    v["output"] = round(max(-24, min(24, g)), 1)
            stem = unicodedata.normalize("NFKD", name).encode("ascii", "ignore").decode()
            d = out / cat
            d.mkdir(parents=True, exist_ok=True)
            u = uuid.uuid5(uuid.NAMESPACE_URL, f"https://github.com/nagualcode/futureadd/{cat}/{name}")
            text = f'uuid = "{u}"\nname = "{name}"\ncategory = "{cat}"\nauthor = "Jardim Sonoro"\ncomment = "{comment}"\n\n[params]\n'
            text += "".join(f"{k} = {x}\n" for k, x in v.items())
            (d / f"{stem}.preset").write_text(text, encoding="utf-8")
            files.append(f"{cat}/{stem}.preset")
    rs = f"// Generated by tools/gen_presets.py.\nconst FILES: [&str; {len(files)}] = [\n"
    rs += "".join(f'    include_str!("../factory/{f}"),\n' for f in files) + "];\n"
    (ROOT / "src/preset_files.rs").write_text(rs)
    print(len(files), "presets")


if __name__ == "__main__":
    main()
