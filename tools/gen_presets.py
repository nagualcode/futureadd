#!/usr/bin/env python3
"""The factory presets: writes factory/<Effect>/*.preset and src/preset_files.rs.

    python3 tools/gen_presets.py              # files, output at 0 dB
    futureadd-render presets > /tmp/m.tsv     # what each of them measures
    python3 tools/gen_presets.py /tmp/m.tsv   # files again, levels evened

A preset says only what differs from the plug-in as it opens. The first of
every family says nothing at all: it is the effect with its knobs where the
original puts them, and only its level is ours.
"""
import sys
import unicodedata
import uuid
from pathlib import Path

ROOT = Path(__file__).parent.parent
EFFECT = "Bend Shift Detune Harmony Yawn Spiral Talk Lamp Steps Chance".split()
KEY = "E F Gb G Ab A Bb B C Db D Eb".split()
SCALE = "major minor dorian mixolydian lydian harmonic".split()
UP = {"8 down": 0, "7 down": 1, "6 down": 2, "5 down": 3, "4 down": 4, "3 down": 5, "2 down": 6, "2 up": 7, "3 up": 8, "4 up": 9, "5 up": 10, "6 up": 11, "7 up": 12, "8 up": 13}


def bend(way, pedal, mix=1):
    return dict(bend_way=way, bend_pedal=pedal, bend_mix=mix)


def shift(by, mix):
    return dict(shift_by=by, shift_mix=mix)


def detune(by, level):
    return dict(detune_by=by, detune_level=level)


def harmony(by, key, scale, mix):
    return dict(harmony_by=UP[by], harmony_key=KEY.index(key), harmony_scale=SCALE.index(scale), harmony_mix=mix)


def yawn(pedal, ring, size):
    return dict(yawn_pedal=pedal, yawn_ring=ring, yawn_size=size)


def spiral(rate, ring, size):
    return dict(spiral_rate=rate, spiral_ring=ring, spiral_size=size)


def talk(word, size, sense, rise, fall):
    return dict(talk_word=["aye", "yeah"].index(word), talk_size=size, talk_sense=sense, talk_rise=rise, talk_fall=fall)


def lamp(rate, depth, way, level):
    return dict(lamp_rate=rate, lamp_depth=depth, lamp_way=["chorus", "vibrato"].index(way), lamp_level=level)


def steps(rate, reach):
    return dict(steps_rate=rate, steps_reach=reach)


def chance(rate, reach):
    return dict(chance_rate=rate, chance_reach=reach)


P = {
 "Bend": [
  ("Toe Down", "As it opens: everything an octave up.", {}),
  ("Two Octaves and a Siren", "Rock the treadle and the neighbours come out.", bend(1, 1)),
  ("Bass Player Is Late", "The octave below, and you. Start without him.", bend(5, 1, .5)),
  ("Power Chord for One Finger", "A fifth above, and you. Heel down it is a fourth.", bend(11, 1, .5)),
  ("Steel Guitar, No Steel", "A major third above. Heel down it is a second: move it slowly.", bend(9, 1, .5)),
  ("Off the Balcony", "Caught a third of the way down. Push for the rest.", bend(7, .33)),
 ],
 "Shift": [
  ("Fifth Wheel", "As it opens: a fifth above, a little under what you play.", {}),
  ("Cellar", "An octave below, both of you at full.", shift(-12, .5)),
  ("Twelve Strings, Six Fingers", "An octave above, kept in the background.", shift(12, .3)),
  ("Baritone Monday", "The whole guitar a fourth down. The strings stay as they are.", shift(-5, 1)),
  ("Capo on the Twelfth", "The whole guitar an octave up, for small hands.", shift(12, 1)),
  ("Organ Loft", "An octave and a fifth above, as one of the pipes does.", shift(19, .35)),
 ],
 "Detune": [
  ("Twelve Cents", "As it opens: twelve cents flat, as loud as it gets.", {}),
  ("Nearly in Tune", "Four cents. Leave it on.", detune(4, .7)),
  ("Twin Sister", "Nine cents sharp, and she knows it.", detune(9, .85)),
  ("Bar Piano", "Twenty-two cents flat, and nobody has called the man.", detune(-22, 1)),
  ("Wide Coat", "Six cents flat, half as loud. One notices when it is taken off.", detune(-6, .5)),
  ("Seasick Strings", "All the way. Look at the horizon.", detune(24, 1)),
 ],
 "Harmony": [
  ("Thirds in A", "As it opens: a third above, in A major.", {}),
  ("Twin Leads, One Fee", "A third above in E minor, both at full.", harmony("3 up", "E", "minor", .5)),
  ("Sixths by the River", "A sixth below in G major.", harmony("6 down", "G", "major", .45)),
  ("Festa Junina", "Thirds in D, as two brothers sing them.", harmony("3 up", "D", "major", .5)),
  ("Harpsichord Argument", "A third below in A harmonic minor. Neither gives way.", harmony("3 down", "A", "harmonic", .5)),
  ("Monks", "Fourths below, whatever the key. Candles not included.", harmony("4 down", "D", "dorian", .5)),
 ],
 "Yawn": [
  ("Toe Heavy", "As it opens. It wants a foot, or a line of automation.", {}),
  ("Half Asleep", "Both resonances on one spot. The slightest move wakes them.", yawn(.5, .85, 34)),
  ("Small Cat", "The same, for a small mouth.", yawn(.2, .8, 6)),
  ("Cupped Hands", "Hardly rings. Useful all evening.", yawn(.3, .3, 26)),
  ("Railway Arch", "A large hollow place and a train that does not come.", yawn(.68, .95, 47)),
  ("At the Dentist", "As wide as it goes.", yawn(1, 1, 20)),
 ],
 "Spiral": [
  ("Never the Same Stair", "As it opens: up, and up, and up.", {}),
  ("Slow Planet", "Ten seconds to a day.", spiral(.1, .75, 10)),
  ("Corkscrew", "All the ring there is.", spiral(.45, 1, 22)),
  ("Ceiling Fan", "Summer, afternoon, a hotel.", spiral(3.2, .4, 30)),
  ("Washing Machine", "Third programme, no spin.", spiral(2.3, .9, 47)),
  ("Mermaid", "Slowly, from below.", spiral(.2, .6, 38)),
 ],
 "Talk": [
  ("Aye", "As it opens: aye, on every note.", {}),
  ("Yeah", "The other word, quicker.", talk("yeah", 20, .65, .4, 1.8)),
  ("Robots' Choir Practice", "Short, exact, all of them at once.", talk("aye", 5, .85, .25, .7)),
  ("Baby Talk", "A very small mouth.", talk("aye", 0, .7, .16, .5)),
  ("Grandfather", "A large one, and time.", talk("aye", 40, .6, .9, 3)),
  ("Slow Learner", "It gets there. Play long notes.", talk("yeah", 30, .7, 1.7, 4.5)),
 ],
 "Lamp": [
  ("Sixty Watts", "As it opens.", {}),
  ("Festival, Mud", "Slow and deep, the dry sound beside it.", lamp(1.1, .85, "chorus", 1)),
  ("Night Light", "So slow that one doubts it.", lamp(.5, .35, "chorus", .8)),
  ("Seaside Vibrato", "No dry sound: it bends and does not swirl.", lamp(4.6, .25, "vibrato", 1)),
  ("Loose Contact", "As fast as it breathes.", lamp(6.3, .5, "vibrato", 1)),
  ("Sunday Organ", "For chords that are held.", lamp(5.6, .7, "chorus", .9)),
 ],
 "Steps": [
  ("Short Stairs", "As it opens: quick, and low on the wall.", {}),
  ("Sixteenths at 120", "Eight a second. Keep to it, it will not keep to you.", steps(8, .7)),
  ("Eighths at 120", "Four a second.", steps(4, .55)),
  ("Eighths at 90", "Three a second, and they do not climb far.", steps(3, .35)),
  ("Typing Pool", "Ten a second, all over the wall.", steps(10, 1)),
  ("Slow Lift", "One floor a second, in no order.", steps(1, .85)),
 ],
 "Chance": [
  ("Loaded Dice", "As it opens: quick, and mostly low.", {}),
  ("Science Teacher", "Five a second. The blackboard is behind you.", chance(5, .6)),
  ("Old Computer, Thinking", "Nine a second, all over the place.", chance(9, 1)),
  ("Rain on a Tin Roof", "Ten a second and half of what you play.", dict(chance(10, .5), blend=.7)),
  ("Second Thoughts", "Not quite three a second.", chance(2.7, .5)),
  ("Lighthouse", "One a second, a long way up.", chance(1, 1)),
 ],
}


def main():
    # Name -> loudness and peak, measured with the output at 0 dB, and those
    # of what was played.
    seen = {}
    if len(sys.argv) > 1:
        for l in Path(sys.argv[1]).read_text(encoding="utf-8").splitlines()[1:]:
            n, _, lufs, peak, *_ = l.split("\t")
            seen[n] = (float(lufs), float(peak))
    files = []
    for cat, items in P.items():
        for name, comment, v in items:
            v = dict(v)
            if EFFECT.index(cat):
                v = dict(effect=EFFECT.index(cat), **v)
            if name in seen:
                lufs, peak = seen[name]
                # As loud as what goes in, unless a peak objects.
                g = max(-24, min(12, seen["(the guitar itself)"][0] - lufs, -1 - peak))
                if abs(g) >= .1:
                    v["output"] = round(g, 1)
            stem = unicodedata.normalize("NFKD", name).encode("ascii", "ignore").decode().replace("'", "")
            d = ROOT / "factory" / cat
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
    for f in sorted((ROOT / "factory").rglob("*.preset")):
        if str(f.relative_to(ROOT / "factory")) not in files:
            print("not one of them any more, take it away:", f)


if __name__ == "__main__":
    main()
