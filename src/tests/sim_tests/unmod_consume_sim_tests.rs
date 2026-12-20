//! `unmod-consume`: a Karabiner-style mandatory-modifier trigger.
//!
//! Left Command-A produces B with Command hidden for B only. Q is mapped to A
//! independently and must keep the user's held Command.

use super::*;

const CFG: &str = "
 (defcfg)
 (defsrc lmet rmet lsft lctl a q)
 (deflayer base
   lmet rmet lsft lctl
   (switch ((input real lmet)) (unmod-consume (lmet) b) break () a break)
   a)
";

fn run(input: &str) -> String {
    simulate(CFG, input).no_time().to_ascii()
}

#[test]
fn plain_and_right_command_a_are_unchanged() {
    assert_eq!("dn:A up:A", run("d:a t:20 u:a t:20"));
    assert_eq!(
        "dn:RGui dn:A up:A up:RGui",
        run("d:rmet t:20 d:a t:20 u:a t:20 u:rmet t:20")
    );
}

#[test]
fn left_command_a_produces_b_with_command_hidden() {
    assert_eq!(
        "dn:LGui up:LGui dn:B up:B dn:LGui up:LGui",
        run("d:lmet t:20 d:a t:20 u:a t:20 u:lmet t:20")
    );
}

#[test]
fn left_command_shift_a_keeps_shift() {
    assert_eq!(
        "dn:LGui dn:LShift up:LGui dn:B up:B dn:LGui up:LShift up:LGui",
        run("d:lmet t:20 d:lsft t:20 d:a t:20 u:a t:20 u:lsft t:20 u:lmet t:20")
    );
}

#[test]
fn independent_key_after_release_keeps_command() {
    // Hold left Command, tap A, tap Q, release Command: B, then Command-A.
    assert_eq!(
        "dn:LGui up:LGui dn:B up:B dn:LGui dn:A up:A up:LGui",
        run("d:lmet t:20 d:a t:20 u:a t:20 d:q t:20 u:q t:20 u:lmet t:20")
    );
}

#[test]
fn independent_key_while_trigger_held_restores_command() {
    // Q pressed while A still holds B: Command returns before Q emits A.
    assert_eq!(
        "dn:LGui up:LGui dn:B dn:LGui dn:A up:A up:B up:LGui",
        run("d:lmet t:20 d:a t:20 d:q t:20 u:q t:20 u:a t:20 u:lmet t:20")
    );
}

#[test]
fn repeated_trigger_then_independent_key() {
    // Tap A twice, then Q: B twice, then Command-A. Q's A must not become B.
    assert_eq!(
        "dn:LGui up:LGui dn:B up:B dn:LGui up:LGui dn:B up:B dn:LGui dn:A up:A up:LGui",
        run("d:lmet t:20 d:a t:20 u:a t:20 d:a t:20 u:a t:20 d:q t:20 u:q t:20 u:lmet t:20")
    );
}

#[test]
fn command_released_before_trigger_then_q_is_plain() {
    // Release Command while A is held, then tap Q: B balanced, Q gives plain A.
    assert_eq!(
        "dn:LGui up:LGui dn:B dn:A up:A up:B",
        run("d:lmet t:20 d:a t:20 u:lmet t:20 d:q t:20 u:q t:20 u:a t:20")
    );
}

#[test]
fn unmod_still_hides_command_for_independent_key() {
    // Existing `unmod` semantics are unchanged: Q loses Command while A is held.
    let result = simulate(
        "
         (defcfg)
         (defsrc lmet a q)
         (deflayer base
           lmet
           (switch ((input real lmet)) (unmod (lmet) b) break () a break)
           a)
        ",
        "d:lmet t:20 d:a t:20 d:q t:20 u:q t:20 u:a t:20 u:lmet t:20",
    )
    .no_time()
    .to_ascii();
    assert_eq!(
        "dn:LGui up:LGui dn:B dn:A up:A up:B dn:LGui up:LGui",
        result
    );
}

#[test]
#[should_panic]
fn unmod_consume_requires_a_modifier_list() {
    simulate(
        "
         (defcfg)
         (defsrc a)
         (deflayer base (unmod-consume b))
        ",
        "",
    );
}

const TWO_SOURCES_CFG: &str = "
 (defcfg)
 (defsrc lmet a s q)
 (deflayer base
   lmet
   (switch ((input real lmet)) (unmod-consume (lmet) b) break () a break)
   (switch ((input real lmet)) (unmod-consume (lmet) b) break () s break)
   a)
";

#[test]
fn two_sources_targeting_one_output_stay_balanced() {
    // A then S both map to B under left Command. B goes down once and up once
    // only after both are released, whichever is released first; Q afterwards
    // still gets the held Command.
    for (first_up, second_up) in [("a", "s"), ("s", "a")] {
        let out = simulate(
            TWO_SOURCES_CFG,
            &format!(
                "d:lmet t:20 d:a t:20 d:s t:20 u:{first_up} t:20 u:{second_up} t:20 \
                 d:q t:20 u:q t:20 u:lmet t:20"
            ),
        )
        .no_time()
        .to_ascii();
        assert_eq!(
            "dn:LGui up:LGui dn:B up:B dn:LGui dn:A up:A up:LGui", out,
            "release order {first_up} then {second_up}"
        );
    }
}

#[test]
fn two_sources_identical_alias_stay_balanced() {
    // The same alias at two positions shares one action allocation. Releasing
    // either source must not strand the other's press or its output.
    let cfg = "
     (defcfg)
     (defsrc lmet a s q)
     (defalias cb (switch ((input real lmet)) (unmod-consume (lmet) b) break () a break))
     (deflayer base lmet @cb @cb a)
    ";
    for (first_up, second_up) in [("a", "s"), ("s", "a")] {
        let out = simulate(
            cfg,
            &format!(
                "d:lmet t:20 d:s t:20 d:a t:20 u:{first_up} t:20 u:{second_up} t:20 \
                 d:q t:20 u:q t:20 u:lmet t:20"
            ),
        )
        .no_time()
        .to_ascii();
        assert_eq!(
            "dn:LGui up:LGui dn:B up:B dn:LGui dn:A up:A up:LGui", out,
            "release order {first_up} then {second_up}"
        );
    }
}

/// Reload `k` from `cfg` written to a file this test owns.
fn live_reload(k: &mut Kanata, cfg: &str, name: &str) {
    let dir = std::env::temp_dir().join(format!(
        "kanata-unmod-consume-{name}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("a writable temp dir");
    let path = dir.join("reload.kbd");
    std::fs::write(&path, cfg).expect("a writable config");
    k.cfg_paths = vec![path.clone()];
    k.cur_cfg_idx = 0;
    let outcome = k.do_live_reload(&None);
    let _ = std::fs::remove_dir_all(&dir);
    outcome.expect("the reload succeeds");
}

fn press(k: &mut Kanata, key: &str, value: KeyValue) {
    let code = str_to_oscode(key).expect("valid keycode");
    k.handle_input_event(&KeyEvent::new(code, value))
        .expect("input handles fine");
    match value {
        KeyValue::Release => {
            crate::PRESSED_KEYS.lock().remove(&code);
        }
        _ => {
            #[cfg(not(all(target_os = "windows", not(feature = "interception_driver"))))]
            crate::PRESSED_KEYS.lock().insert(code);
            #[cfg(all(target_os = "windows", not(feature = "interception_driver")))]
            crate::PRESSED_KEYS
                .lock()
                .insert(code, web_time::Instant::now());
        }
    }
    for _ in 0..20 {
        k.tick_ms(1, &None).expect("ticks fine");
    }
}

#[test]
fn live_reload_while_trigger_held_leaves_nothing_stuck() {
    init_log();
    let _lk = cfg_parse_guard();
    let mut k = Kanata::new_from_str(CFG, Default::default()).expect("cfg parses");
    press(&mut k, "lmet", KeyValue::Press);
    press(&mut k, "a", KeyValue::Press);
    live_reload(&mut k, CFG, "held");
    press(&mut k, "a", KeyValue::Release);
    press(&mut k, "lmet", KeyValue::Release);
    // After everything is physically up, a plain A must type plain A: no B
    // left down and no press still hiding or re-adding keys.
    let before = k.kbd_out.outputs.events.len();
    press(&mut k, "a", KeyValue::Press);
    press(&mut k, "a", KeyValue::Release);
    let after = k.kbd_out.outputs.events[before..].join(" ");
    let all = k.kbd_out.outputs.events.join(" ");
    let downs = |key: &str| all.matches(&format!("out:↓{key}")).count();
    let ups = |key: &str| all.matches(&format!("out:↑{key}")).count();
    assert_eq!(downs("B"), ups("B"), "B left down: {all}");
    assert_eq!(downs("LGui"), ups("LGui"), "LGui unbalanced: {all}");
    assert!(
        after.contains("out:↓A") && !after.contains("B"),
        "plain A after reload was wrong: {after} (all: {all})"
    );
}

#[test]
fn hardware_repeat_of_trigger_repeats_output_without_command() {
    // OS key repeat of the held trigger repeats B and never re-adds Command
    // or emits the physical A.
    let out = run("d:lmet t:20 d:a t:20 r:a t:20 r:a t:20 u:a t:20 u:lmet t:20");
    assert!(!out.contains("A"), "{out}");
    assert_eq!(3, out.matches("dn:B").count(), "B did not repeat: {out}");
    let between = out
        .split_once("dn:B")
        .and_then(|(_, rest)| rest.split_once("up:B"))
        .map(|(mid, _)| mid.to_string())
        .unwrap_or_else(|| panic!("no balanced B: {out}"));
    assert!(
        !between.contains("LGui"),
        "Command came back during B: {out}"
    );
}
