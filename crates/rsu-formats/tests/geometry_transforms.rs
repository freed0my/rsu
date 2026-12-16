use rsu_core::{from_fx, to_fx, ExperimentalRules, NestedKind, ObjectKind};
use rsu_formats::osu::{parse, PracticeDifficulty};

const ASYMMETRIC_SLIDER_MAP: &str = "\
osu file format v14
[General]
StackLeniency: 0.7
[Difficulty]
CircleSize: 4
OverallDifficulty: 8
ApproachRate: 9
HPDrainRate: 5
SliderMultiplier: 1.0
SliderTickRate: 1.0
[TimingPoints]
0,500,4,1,0,50,1,0
[HitObjects]
100,100,1000,2,0,L|380:100,2,280
";

#[test]
fn reverse_sliders_reverses_path_and_mirrors_ticks() {
    // 100 px/beat, 280 px length -> 2.8 beats = 1400 ms per span, ticks at d=100 and d=200 (asymmetric!).
    let map = parse(ASYMMETRIC_SLIDER_MAP.as_bytes()).unwrap();
    let normal = map.to_chart();
    let reversed = map.to_chart_with_practice(
        0,
        PracticeDifficulty {
            exp: ExperimentalRules { reverse_sliders: true, ..Default::default() },
            ..Default::default()
        },
    );

    let (no, ro) = (normal.objects[0], reversed.objects[0]);
    let (ns, rs) = (normal.slider(&no), reversed.slider(&ro));

    // Head and tail swapped: normal starts at (100, 100), ends at (380, 100) after 1 pass.
    assert_eq!((from_fx(no.x), from_fx(no.y)), (100.0, 100.0));
    assert_eq!((from_fx(ro.x), from_fx(ro.y)), (380.0, 100.0));

    let np = normal.slider_path(ns);
    let rp = reversed.slider_path(rs);
    assert_eq!(np.len(), rp.len());
    for (a, b) in np.iter().zip(rp.iter().rev()) {
        assert_eq!((a.x, a.y), (b.x, b.y));
    }

    // Check nested events: normal span 0 ticks at d=100 (x=200, t=1_500_000) and d=200 (x=300, t=2_000_000).
    // Reversed span 0 visits x=300 first (t=1_400_000) and x=200 second (t=1_900_000).
    let nn = normal.slider_nested(ns);
    let rn = reversed.slider_nested(rs);
    assert_eq!(nn.len(), rn.len());

    let normal_ticks: Vec<_> = nn.iter().filter(|n| n.kind == NestedKind::Tick).collect();
    let rev_ticks: Vec<_> = rn.iter().filter(|n| n.kind == NestedKind::Tick).collect();
    assert_eq!(normal_ticks.len(), 4);
    assert_eq!(rev_ticks.len(), 4);

    // Span 0 ticks: normal (x=200, x=300) -> reversed (x=300, x=200), times mirrored within 1_400_000 us span.
    assert_eq!((from_fx(normal_ticks[0].x), normal_ticks[0].t), (200.0, 1_500_000));
    assert_eq!((from_fx(normal_ticks[1].x), normal_ticks[1].t), (300.0, 2_000_000));
    assert_eq!((from_fx(rev_ticks[0].x), rev_ticks[0].t), (300.0, 1_400_000));
    assert_eq!((from_fx(rev_ticks[1].x), rev_ticks[1].t), (200.0, 1_900_000));

    // Span 1 ticks: normal (x=300, x=200) -> reversed (x=200, x=300).
    assert_eq!((from_fx(normal_ticks[2].x), normal_ticks[2].t), (300.0, 2_800_000));
    assert_eq!((from_fx(normal_ticks[3].x), normal_ticks[3].t), (200.0, 3_300_000));
    assert_eq!((from_fx(rev_ticks[2].x), rev_ticks[2].t), (200.0, 2_900_000));
    assert_eq!((from_fx(rev_ticks[3].x), rev_ticks[3].t), (300.0, 3_400_000));

    // Repeat is now at the old head (100, 100) instead of (380, 100).
    let n_rep = nn.iter().find(|n| n.kind == NestedKind::Repeat).unwrap();
    let r_rep = rn.iter().find(|n| n.kind == NestedKind::Repeat).unwrap();
    assert_eq!(n_rep.t, r_rep.t);
    assert_eq!(from_fx(n_rep.x), 380.0);
    assert_eq!(from_fx(r_rep.x), 100.0);
}

#[test]
fn reverse_sliders_updates_stacking_positions() {
    // 1-span slider from (100, 100) to (240, 100) ending at 1500 ms, followed by a circle at (100, 100) at 1700 ms.
    // Normally, the circle is at the slider's HEAD, not its end (240, 100), so it does NOT stack under the slider end.
    // With reverse_sliders, the slider goes (240, 100) -> (100, 100), so the circle sits on the reversed slider's END
    // and gets pushed down-right!
    let text = "\
osu file format v14
[General]
StackLeniency: 0.7
[Difficulty]
CircleSize: 4
OverallDifficulty: 8
ApproachRate: 9
SliderMultiplier: 1.4
SliderTickRate: 1
[TimingPoints]
0,500,4,1,0,50,1,0
[HitObjects]
100,100,1000,2,0,L|240:100,1,140
100,100,1700,1,0
";
    let map = parse(text.as_bytes()).unwrap();
    let normal = map.to_chart();
    let reversed = map.to_chart_with_practice(
        0,
        PracticeDifficulty {
            exp: ExperimentalRules { reverse_sliders: true, ..Default::default() },
            ..Default::default()
        },
    );

    // Normal: circle at (100, 100) is unstacked.
    assert_eq!((from_fx(normal.objects[1].x), from_fx(normal.objects[1].y)), (100.0, 100.0));
    // Reversed: slider ends at (100, 100), so the circle is pushed down-right (+step).
    let step = 6.4 * 0.57;
    assert!((from_fx(reversed.objects[1].x) - (100.0 + step)).abs() < 0.02);
    assert!((from_fx(reversed.objects[1].y) - (100.0 + step)).abs() < 0.02);
}

#[test]
fn strict_tracking_remove_slider_ticks_strips_only_ticks() {
    let map = parse(ASYMMETRIC_SLIDER_MAP.as_bytes()).unwrap();

    // Flag without strict_tracking enabled should keep ticks.
    let kept = map.to_chart_with_practice(
        0,
        PracticeDifficulty {
            exp: ExperimentalRules {
                strict_tracking: false,
                strict_tracking_remove_slider_ticks: true,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    let kept_nested = kept.slider_nested(kept.slider(&kept.objects[0]));
    assert!(kept_nested.iter().any(|n| n.kind == NestedKind::Tick));

    // Both flags enabled: ticks removed, Repeat and Tail preserved.
    let stripped = map.to_chart_with_practice(
        0,
        PracticeDifficulty {
            exp: ExperimentalRules {
                strict_tracking: true,
                strict_tracking_remove_slider_ticks: true,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    let kinds: Vec<_> =
        stripped.slider_nested(stripped.slider(&stripped.objects[0])).iter().map(|n| n.kind).collect();
    assert_eq!(kinds, vec![NestedKind::Repeat, NestedKind::Tail]);
}

#[test]
fn random_mod_is_deterministic_seed_sensitive_and_in_bounds() {
    let text = "\
osu file format v14
[Difficulty]
CircleSize: 4
OverallDifficulty: 8
ApproachRate: 9
[TimingPoints]
0,500,4,1,0,50,1,0
[HitObjects]
100,100,1000,1,0
200,150,2000,1,0
80,130,3000,2,0,B|160:30|220:180,1,180
256,192,5000,8,0,6000
400,300,7000,1,0
";
    let map = parse(text.as_bytes()).unwrap();
    let build = |seed| {
        map.to_chart_with_practice(
            0,
            PracticeDifficulty {
                exp: ExperimentalRules { random: true, random_seed: seed, ..Default::default() },
                ..Default::default()
            },
        )
    };

    let a1 = build(42);
    let a2 = build(42);
    let b = build(43);

    // 100% deterministic with same seed.
    assert_eq!(
        a1.objects.iter().map(|o| (o.x, o.y)).collect::<Vec<_>>(),
        a2.objects.iter().map(|o| (o.x, o.y)).collect::<Vec<_>>(),
    );
    assert_eq!(a1.path, a2.path);

    // Different seeds produce different positions.
    assert_ne!(
        a1.objects.iter().map(|o| (o.x, o.y)).collect::<Vec<_>>(),
        b.objects.iter().map(|o| (o.x, o.y)).collect::<Vec<_>>(),
    );

    // All circles and slider path vertices stay inside [0, 512] x [0, 384], and spinner stays centered.
    for chart in [&a1, &b] {
        for o in &chart.objects {
            if o.kind == ObjectKind::Spinner {
                assert_eq!((o.x, o.y), (to_fx(256.0), to_fx(192.0)));
                continue;
            }
            let (x, y) = (from_fx(o.x), from_fx(o.y));
            assert!((0.0..=512.0).contains(&x), "x out of bounds: {x}");
            assert!((0.0..=384.0).contains(&y), "y out of bounds: {y}");
            if o.kind == ObjectKind::Slider {
                for p in chart.slider_path(chart.slider(o)) {
                    let (px, py) = (from_fx(p.x), from_fx(p.y));
                    assert!((0.0..=512.0).contains(&px), "slider px out of bounds: {px}");
                    assert!((0.0..=384.0).contains(&py), "slider py out of bounds: {py}");
                }
            }
        }
    }

    // Slider shape is preserved (translated as a rigid body).
    let base = map.to_chart();
    let base_path = base.slider_path(base.slider(&base.objects[2]));
    let rand_path = a1.slider_path(a1.slider(&a1.objects[2]));
    assert_eq!(base_path.len(), rand_path.len());
    let dx = rand_path[0].x - base_path[0].x;
    let dy = rand_path[0].y - base_path[0].y;
    for (bp, rp) in base_path.iter().zip(rand_path) {
        assert!(((rp.x - bp.x) - dx).abs() <= 1);
        assert!(((rp.y - bp.y) - dy).abs() <= 1);
    }
}

#[test]
fn playfield_rotation_90_and_180_and_stretch() {
    let text = "\
osu file format v14
[Difficulty]
CircleSize: 4
OverallDifficulty: 8
ApproachRate: 9
[TimingPoints]
0,500,4,1,0,50,1,0
[HitObjects]
356,192,1000,1,0
156,92,3000,2,0,L|256:92,1,100
";
    let map = parse(text.as_bytes()).unwrap();

    // 90° clockwise around (256, 192): (356, 192) -> (256, 292).
    let rot90 = map.to_chart_with_practice(
        0,
        PracticeDifficulty {
            exp: ExperimentalRules { playfield_rotation: 90.0, ..Default::default() },
            ..Default::default()
        },
    );
    assert!((from_fx(rot90.objects[0].x) - 256.0).abs() < 0.01);
    assert!((from_fx(rot90.objects[0].y) - 292.0).abs() < 0.01);
    // Slider head (156, 92) -> dx=-100, dy=-100 -> rx=100, ry=-100 -> (356, 92).
    // Slider tail (256, 92) -> dx=0, dy=-100 -> rx=100, ry=0 -> (356, 192).
    let s90 = rot90.slider_path(rot90.slider(&rot90.objects[1]));
    assert!((from_fx(s90[0].x) - 356.0).abs() < 0.01);
    assert!((from_fx(s90[0].y) - 92.0).abs() < 0.01);
    assert!((from_fx(s90.last().unwrap().x) - 356.0).abs() < 0.01);
    assert!((from_fx(s90.last().unwrap().y) - 192.0).abs() < 0.01);

    // 180° rotation matches flip_left_right + flip_up_down on unstacked objects and sliders.
    let rot180 = map.to_chart_with_practice(
        0,
        PracticeDifficulty {
            exp: ExperimentalRules { playfield_rotation: 180.0, ..Default::default() },
            ..Default::default()
        },
    );
    let flipped = map.to_chart_with_practice(
        0,
        PracticeDifficulty {
            exp: ExperimentalRules { flip_left_right: true, flip_up_down: true, ..Default::default() },
            ..Default::default()
        },
    );
    for (a, b) in rot180.objects.iter().zip(&flipped.objects) {
        assert!((a.x - b.x).abs() <= 1);
        assert!((a.y - b.y).abs() <= 1);
    }
    for (a, b) in rot180.slider_path(rot180.slider(&rot180.objects[1])).iter().zip(flipped.slider_path(flipped.slider(&flipped.objects[1]))) {
        assert!((a.x - b.x).abs() <= 1);
        assert!((a.y - b.y).abs() <= 1);
    }

    // Playfield stretch around (256, 192): stretch_x = 0.5, stretch_y = 1.5.
    let stretched = map.to_chart_with_practice(
        0,
        PracticeDifficulty {
            exp: ExperimentalRules { playfield_stretch_x: 0.5, playfield_stretch_y: 1.5, ..Default::default() },
            ..Default::default()
        },
    );
    // (356, 192) -> (256 + 100*0.5, 192) = (306, 192).
    assert!((from_fx(stretched.objects[0].x) - 306.0).abs() < 0.01);
    assert!((from_fx(stretched.objects[0].y) - 192.0).abs() < 0.01);
    // (156, 92) -> (256 - 100*0.5, 192 - 100*1.5) = (206, 42).
    assert!((from_fx(stretched.objects[1].x) - 206.0).abs() < 0.01);
    assert!((from_fx(stretched.objects[1].y) - 42.0).abs() < 0.01);

    // Extreme stretch values are clamped to [0.25, 2.0].
    let clamped = map.to_chart_with_practice(
        0,
        PracticeDifficulty {
            exp: ExperimentalRules { playfield_stretch_x: 0.01, playfield_stretch_y: 10.0, ..Default::default() },
            ..Default::default()
        },
    );
    // (356, 192) with stretch_x clamped to 0.25 -> (281, 192).
    assert!((from_fx(clamped.objects[0].x) - 281.0).abs() < 0.01);
    // (156, 92) with stretch_y clamped to 2.0 -> 192 - 100*2.0 = -8.
    assert!((from_fx(clamped.objects[1].y) - (-8.0)).abs() < 0.01);
}

#[test]
fn extended_ar_cs_od_ranges_are_clean_and_safe() {
    let map = parse(b"osu file format v14\n[HitObjects]\n100,100,1000,1,0\n100,100,1100,1,0\n").unwrap();

    // Negative AR (-10.0 and -5.0): preempt > 1800 ms.
    let ar_neg10 = map.to_chart_with_practice(0, PracticeDifficulty { ar: Some(-10.0), ..Default::default() });
    let ar_neg5 = map.to_chart_with_practice(0, PracticeDifficulty { ar: Some(-5.0), ..Default::default() });
    assert_eq!(ar_neg10.preempt, 3_000_000);
    assert_eq!(ar_neg5.preempt, 2_400_000);
    assert!(ar_neg10.fade_in > 0);

    // AR > 10 (11.0, 12.0, 12.5, and clamped above 12.5): preempt down to 75 ms, never <= 0.
    let ar_11 = map.to_chart_with_practice(0, PracticeDifficulty { ar: Some(11.0), ..Default::default() });
    let ar_12 = map.to_chart_with_practice(0, PracticeDifficulty { ar: Some(12.0), ..Default::default() });
    let ar_12_5 = map.to_chart_with_practice(0, PracticeDifficulty { ar: Some(12.5), ..Default::default() });
    let ar_clamped = map.to_chart_with_practice(0, PracticeDifficulty { ar: Some(20.0), ..Default::default() });
    assert_eq!(ar_11.preempt, 300_000);
    assert_eq!(ar_12.preempt, 150_000);
    assert_eq!(ar_12_5.preempt, 75_000);
    assert_eq!(ar_clamped.preempt, 75_000);
    assert!(ar_12_5.preempt > 0 && ar_12_5.fade_in > 0);

    // Negative CS (-5.0) and high CS (12.1): large/small positive radii without overflow.
    let cs_neg5 = map.to_chart_with_practice(0, PracticeDifficulty { cs: Some(-5.0), ..Default::default() });
    let cs_0 = map.to_chart_with_practice(0, PracticeDifficulty { cs: Some(0.0), ..Default::default() });
    let cs_max = map.to_chart_with_practice(0, PracticeDifficulty { cs: Some(12.1), ..Default::default() });
    assert!(cs_neg5.radius > cs_0.radius);
    assert!(cs_neg5.follow_radius > cs_neg5.radius);
    assert!(cs_max.radius > 0 && cs_max.follow_radius > 0);

    // OD > 10 (11.0 and clamped): windows remain >= 0 and tighter than OD 10.
    let od_10 = map.to_chart_with_practice(0, PracticeDifficulty { od: Some(10.0), ..Default::default() });
    let od_11 = map.to_chart_with_practice(0, PracticeDifficulty { od: Some(11.0), ..Default::default() });
    let od_clamped = map.to_chart_with_practice(0, PracticeDifficulty { od: Some(15.0), ..Default::default() });
    assert_eq!(od_11.window_300, 13_500);
    assert_eq!(od_11.window_100, 51_500);
    assert_eq!(od_11.window_50, 89_500);
    assert!(od_11.window_300 < od_10.window_300 && od_11.window_300 >= 0);
    assert_eq!(od_clamped.window_300, od_11.window_300);
}

#[test]
fn exp_flags_match_legacy_practice_booleans() {
    let text = "\
osu file format v14
[HitObjects]
100,100,1000,1,0
256,192,2000,8,0,2500
100,100,3000,1,0
";
    let map = parse(text.as_bytes()).unwrap();
    let legacy = map.to_chart_with_practice(
        0,
        PracticeDifficulty { flip_left_right: true, flip_up_down: true, no_spinners: true, ..Default::default() },
    );
    let via_exp = map.to_chart_with_practice(
        0,
        PracticeDifficulty {
            exp: ExperimentalRules { flip_left_right: true, flip_up_down: true, no_spinners: true, ..Default::default() },
            ..Default::default()
        },
    );
    assert_eq!(legacy.objects.len(), via_exp.objects.len());
    for (a, b) in legacy.objects.iter().zip(&via_exp.objects) {
        assert_eq!((a.t, a.x, a.y, a.combo_number, a.combo_index), (b.t, b.x, b.y, b.combo_number, b.combo_index));
    }
}
