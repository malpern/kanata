//! A reload requested in the middle of typing must not lose a keystroke.

use super::*;

const CFG: &str = "
 (defcfg concurrent-tap-hold yes)
 (defsrc a d k m q w e r t g o l)
 (deflayer base
   a
   (tap-hold 200 200 d lsft)
   (tap-dance 200 (k y))
   (macro m 20 m)
   (chord pair q) (chord pair w)
   e r
   (tap-dance-eager 200 (k y))
   (tap-hold 200 200 g lctl)
   (one-shot 200 (layer-while-held next))
   (layer-while-held next))
 (deflayer next c _ _ _ _ _ _ _ _ _ _ _)
 (defchords pair 50 (q) q (w) w (q w) z)
 (defchordsv2 (e r) x 50 all-released ())
";

/// Type `input` and request a reload `at` ms in. The next config turns A into B.
fn type_across_reload(name: &str, input: &str, at: usize) -> String {
    let mut k = Kanata::new_from_str(CFG, Default::default()).expect("cfg parses");
    let dir = std::env::temp_dir().join(format!("kanata-reload-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a writable temp dir");
    let path = dir.join("reload.kbd");
    let next = CFG.replace("(deflayer base\n   a", "(deflayer base\n   b");
    // Another layer moves the held one along: it is found by name, not by place.
    let next = next.replace(
        "(deflayer next",
        "(deflayer added f _ _ _ _ _ _ _ _ _ _ _)\n (deflayer next",
    );
    std::fs::write(&path, next).expect("a writable config");
    k.cfg_paths = vec![path];
    k.cur_cfg_idx = 0;

    let mut now = 0;
    for step in input.split_whitespace() {
        let (kind, value) = step.split_once(':').expect("kind:value");
        if kind == "t" {
            for _ in 0..value.parse().expect("milliseconds") {
                if now == at {
                    k.request_live_reload();
                }
                // The processing loop checks both before and after each tick.
                k.live_reload_if_ready(&None);
                k.tick_ms(1, &None).expect("ticks fine");
                k.live_reload_if_ready(&None);
                now += 1;
            }
        } else {
            let value_of = if kind == "d" {
                KeyValue::Press
            } else {
                KeyValue::Release
            };
            let code = str_to_oscode(value).expect("valid keycode");
            k.handle_input_event(&KeyEvent::new(code, value_of))
                .expect("input handles fine");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    let events = k.kbd_out.outputs.events.join("\n");
    events
        .lines()
        .filter_map(|event| event.strip_prefix("out:↓"))
        .collect()
}

#[test]
fn live_reload_while_typing_keeps_every_key() {
    init_log();
    let _lk = cfg_parse_guard();
    // Each ends with a pause and an A, which types B once the reload is done.
    for (name, input, expected) in [
        ("plain", "d:e t:20 u:e t:400 d:a t:20 u:a t:20", "EB"),
        ("tap-hold", "d:d t:20 u:d t:400 d:a t:20 u:a t:20", "DB"),
        (
            "tap-hold-two",
            "d:d t:9 u:d d:d t:20 u:d t:400 d:a t:20 u:a t:20",
            "DDB",
        ),
        ("tap-dance", "d:k t:20 u:k t:400 d:a t:20 u:a t:20", "KB"),
        (
            "double-tap",
            "d:k t:20 u:k t:40 d:k t:20 u:k t:400 d:a t:20 u:a t:20",
            "YB",
        ),
        (
            "eager",
            "d:t t:20 u:t t:20 d:t t:20 u:t t:400 d:a t:20 u:a t:20",
            "KYB",
        ),
        (
            "two-tap-holds",
            "d:d t:20 d:g t:20 u:g t:20 u:d t:400 d:a t:20 u:a t:20",
            "DGB",
        ),
        (
            "one-shot-layer",
            "d:o t:10 u:o t:60 d:a t:20 u:a t:400 d:a t:20 u:a t:20",
            "CB",
        ),
        (
            "held-layer",
            "d:l t:70 d:a t:20 u:a t:1500 d:a t:20 u:a t:20 u:l t:400 d:a t:20 u:a t:20",
            "CCB",
        ),
        ("macro", "d:m t:20 u:m t:400 d:a t:20 u:a t:20", "MMB"),
        (
            "chord",
            "d:q t:20 d:w t:20 u:q u:w t:400 d:a t:20 u:a t:20",
            "ZB",
        ),
        (
            "chord-v2",
            "d:e t:20 d:r t:20 u:e u:r t:400 d:a t:20 u:a t:20",
            "XB",
        ),
    ] {
        for at in 0..60 {
            assert_eq!(
                expected,
                type_across_reload(name, input, at),
                "{name}, reload requested {at} ms in"
            );
        }
    }
}
