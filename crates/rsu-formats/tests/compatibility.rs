//! Linux rules v4 reference. No device, wall clock or user files.
use rsu_core::auto::autoplay;
use rsu_core::game::{Button::K1, Event, Game, Input, InputKind::*, Summary};
use rsu_core::{Chart, RULESET_VERSION};
use rsu_formats::{md5::md5, osu, replay::Replay};
use std::sync::Arc;

const MAP: &[u8] = b"osu file format v14
[Difficulty]
CircleSize:4
OverallDifficulty:5
HPDrainRate:5
SliderMultiplier:1.4
SliderTickRate:2
[TimingPoints]
0,500,4,2,1,100,1,0
[HitObjects]
128,128,1000,1,0,0:0:0:0:
160,192,2000,2,0,L|300:192,2,140
256,192,4000,8,0,5500
320,128,6000,1,0,0:0:0:0:
";
const END: i64 = 7_000_000;
fn chart() -> Arc<Chart> {
    Arc::new(osu::parse(MAP).unwrap().to_chart())
}

// Captured before platform work. Never derive these bytes from the codec under test.
const V1: &[u8] = &[
    0x54, 0x41, 0x4b, 0x54, 0x52, 0x50, 0x4c, 0x01, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x2a, 0x30, 0x2e,
    0x2e, 0x79, 0x95, 0x74, 0x95, 0x4b, 0xc4, 0xbf, 0x7c, 0x34, 0x82, 0x54, 0x16, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x04, 0x00, 0x74, 0x65, 0x73, 0x74, 0x2c, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00,
    0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0x00, 0x00, 0x00, 0xc6, 0x83,
    0xde, 0x07, 0x7b, 0xaf, 0x41, 0x28, 0xc0, 0xcf, 0x6a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x2e, 0xfb, 0xff, 0xff, 0xff,
    0xff, 0xff, 0xff, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xc8, 0xb8, 0xf4, 0x01, 0x80, 0x80, 0x04, 0x80, 0x80,
    0x04, 0x01, 0x04, 0x02, 0x04, 0xe2, 0xfc, 0x23, 0xa1, 0x77, 0x16, 0xdd, 0xd0,
];
const V2: &[u8] = &[
    0x54, 0x41, 0x4b, 0x54, 0x52, 0x50, 0x4c, 0x02, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x7d, 0x00, 0x2a,
    0x30, 0x2e, 0x2e, 0x79, 0x95, 0x74, 0x95, 0x4b, 0xc4, 0xbf, 0x7c, 0x34, 0x82, 0x54, 0x16, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x04, 0x00, 0x74, 0x65, 0x73, 0x74, 0x2c, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0x00, 0x00, 0x00,
    0xc6, 0x83, 0xde, 0x07, 0x7b, 0xaf, 0x41, 0x28, 0xc0, 0xcf, 0x6a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x2e, 0xfb, 0xff,
    0xff, 0xff, 0xff, 0xff, 0xff, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xc8, 0xb8, 0xf4, 0x01, 0x80, 0x80, 0x04,
    0x80, 0x80, 0x04, 0x01, 0x04, 0x02, 0x04, 0xde, 0xc8, 0x07, 0x2d, 0x03, 0x56, 0x5a, 0x96,
];
#[test]
fn native_replays_keep_wire_format_and_equal_time_order() {
    assert_eq!(RULESET_VERSION, 4);
    let inputs = vec![
        Input { t: -1234, kind: Move { x: 0, y: 0 } },
        Input { t: 1_000_000, kind: Move { x: 128 * 256, y: 128 * 256 } },
        Input { t: 1_000_000, kind: Press(K1) },
        Input { t: 1_000_000, kind: Release(K1) },
    ];

    for (bytes, rate) in [(V1, 0), (V2, 125)] {
        let r = Replay::decode(bytes).unwrap();
        assert_eq!((r.ruleset, r.mods, r.rate_pct), (4, 0, rate));
        assert_eq!(r.map_md5, md5(MAP));
        assert_eq!(r.end_time, END);
        assert_eq!(r.inputs, inputs);
        assert_eq!(Game::simulate(chart(), r.mods, &r.inputs, r.end_time), r.summary);
        if bytes == V2 {
            assert_eq!(r.encode(), bytes);
        }
    }
}

// Drain all inputs through a frame boundary before advancing map time.
fn play(c: Arc<Chart>, inputs: &[Input], steps: &[i64]) -> (Vec<Event>, Vec<u64>, Summary) {
    let mut game = Game::new(c);
    let mut events = vec![];
    let mut hashes = vec![];
    let mut pending = inputs.iter().copied().peekable();
    let mut now = inputs[0].t.min(0);
    let mut frames = steps.iter().cycle();
    for checkpoint in [1_000_000, 2_375_000, 3_000_000, 4_750_000, 5_500_000, END] {
        while now < checkpoint {
            now = (now + frames.next().unwrap()).min(checkpoint);
            while pending.peek().is_some_and(|i| i.t <= now) {
                let i = pending.next().unwrap();
                assert_eq!(game.push(i, &mut |e| events.push(e)), i);
            }
            game.advance_to(now, &mut |e| events.push(e));
        }
        hashes.push(game.state_hash());
    }
    assert!(pending.next().is_none());
    (events, hashes, game.summary())
}

#[test]
fn mixed_map_keeps_judgements_across_frame_schedules() {
    let c = chart();
    let inputs = autoplay(&c, 8000);
    let result = Game::simulate(c.clone(), 0, &inputs, END);
    assert_eq!(
        result,
        Summary { score: 8986, max_combo: 8, n300: 4, n100: 0, n50: 0, miss: 0, state_hash: 13663929741749144910 }
    );
    let reference = play(c.clone(), &inputs, &[END]);
    assert_eq!(reference.2, result);
    for steps in [&[16667][..], &[4167], &[1000], &[125, 35000, 1333, 7200]] {
        let actual = play(c.clone(), &inputs, steps);
        assert_eq!(actual.0, reference.0, "events at {steps:?}");
        assert_eq!(actual.1, reference.1, "checkpoints at {steps:?}");
        assert_eq!(actual.2, result, "summary at {steps:?}");
    }
    assert_eq!(
        reference.1,
        [
            5702251331623424644,
            6613553596255471822,
            7021537174434069083,
            17609847718179099975,
            13059317841704690582,
            result.state_hash
        ]
    );
}

#[test]
fn od5_circle_boundaries_are_inclusive_to_the_microsecond() {
    use rsu_core::game::HitResult::*;
    let c = chart();
    for (edge, inside, outside) in [(49_500, Hit300, Hit100), (99_500, Hit100, Hit50), (149_500, Hit50, Miss)] {
        for sign in [-1, 1] {
            for (offset, expected) in [(edge - 1, inside), (edge, inside), (edge + 1, outside)] {
                let t = 1_000_000 + sign * offset;
                let mut game = Game::new(c.clone());
                let mut events = vec![];
                for kind in [Move { x: 128 * 256, y: 128 * 256 }, Press(K1)] {
                    game.push(Input { t, kind }, &mut |e| events.push(e));
                }
                game.advance_to(1_500_000, &mut |e| events.push(e));
                assert_eq!(game.result(0), Some(expected), "t={t}");
                if expected != Miss {
                    assert_eq!(events, [Event::Judged { object: 0, result: expected, t, error: t - 1_000_000 }]);
                }
            }
        }
    }
}
