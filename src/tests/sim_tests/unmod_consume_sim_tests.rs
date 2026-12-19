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
