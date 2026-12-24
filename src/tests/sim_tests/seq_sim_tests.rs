use super::*;

#[test]
fn special_nop_keys() {
    let result = simulate(
        "(defcfg sequence-input-mode visible-backspaced)
         (defsrc a b c d e)
         (deflayer base sldr nop0 c nop9 0)
         (defvirtualkeys s1 (macro h i))
         (defseq s1 (nop0 c nop9))
        ",
        "d:b d:d t:50 u:b u:d t:50
         d:a d:b d:c t:50 u:a u:b u:c t:50 d:d t:50",
    );
    assert_eq!(
        "t:102ms\nout:↓C\nt:50ms\nout:↑C\nt:48ms\n\
        out:↓BSpace\nout:↑BSpace\n\
        t:2ms\nout:↓H\nt:1ms\nout:↑H\nt:1ms\nout:↓I\nt:1ms\nout:↑I",
        result
    );
}

#[test]
fn chorded_keys_visible_backspaced() {
    let result = simulate(
        "(defcfg sequence-input-mode visible-backspaced)
         (defsrc 0)
         (deflayer base sldr)
         (defvirtualkeys s1 z)
         (defseq s1 (S-(a b)))
        ",
        "d:0 u:0 d:lsft t:50 d:a d:b t:50 u:lsft u:a u:b t:500
         d:0 u:0 d:rsft t:50 d:a d:b t:50 u:rsft u:a u:b t:500
         d:0 u:0 d:rsft t:50 d:a u:rsft t:50 d:b u:a u:b t:500",
    )
    .no_time()
    .to_ascii();
    assert_eq!(
        // 2nd row is buggy/unexpected! RShift isn't released before outputting Z
        // Workarounds:
        // - remap your rsft key to lsft
        // - use release-key in the macro via virtual keys
        // - accept and use the quirky behaviour; maybe it's what you wanted?
        "dn:LShift dn:A dn:B dn:BSpace up:BSpace dn:BSpace up:BSpace up:LShift up:A up:B dn:Z up:Z \
         dn:RShift dn:A dn:B dn:BSpace up:BSpace dn:BSpace up:BSpace up:A up:B dn:Z up:Z up:RShift \
         dn:RShift dn:A up:RShift dn:B up:A up:B",
        result
    );
}

const OVERLAP_CFG: &str = "
    (defcfg sequence-input-mode visible-backspaced)
    (defsrc 0)
    (deflayer base sldr)
    (defvirtualkeys s1 y)
    (defvirtualkeys s2 z)
    (defvirtualkeys s3 l)
    (defvirtualkeys s4 m)
    (defvirtualkeys s5 n)
    (defvirtualkeys s6 o)
    (defvirtualkeys s7 p)
    (defvirtualkeys s8 q)
    (defseq s1 (O-(a b)))
    (defseq s2 (a b))
    (defseq s3 (O-(c d) e))
    (defseq s4 (c d e))
    (defseq s5 (O-(c d) O-(f g)))
    (defseq s6 (O-(c d) f g))
    (defseq s7 (c d O-(f g)))
    ;; (defseq s8 (c d f g)) KNOWN BUGGY CASE! breaks s6 detection
    ";

#[test]
fn overlapping_activate_overlap() {
    let result = simulate(OVERLAP_CFG, "d:0 d:a d:b t:100 u:a u:b u:0");
    assert_eq!(
        "t:1ms\nout:↓A\nt:1ms\nout:↓B\n\
         out:↓BSpace\nout:↑BSpace\nout:↓BSpace\nout:↑BSpace\nt:1ms\nout:↑A\nout:↑B\n\
         out:↓Y\nt:1ms\nout:↑Y",
        result
    );
}

#[test]
fn overlapping_activate_nonoverlap() {
    let result = simulate(OVERLAP_CFG, "d:0 d:a t:10 u:a t:10 d:b t:10 u:b t:10 u:0");
    assert_eq!(
        "t:1ms\nout:↓A\nt:9ms\nout:↑A\nt:10ms\nout:↓B\n\
        out:↓BSpace\nout:↑BSpace\nout:↓BSpace\nout:↑BSpace\n\
        t:1ms\nout:↑B\nout:↓Z\nt:1ms\nout:↑Z",
        result
    );
}

#[test]
fn overlapping_then_nonoverlap_activate_overlap() {
    let result = simulate(OVERLAP_CFG, "d:0 d:c d:d d:e t:100 u:c u:d u:e u:0");
    assert_eq!(
        "t:1ms\nout:↓C\nt:1ms\nout:↓D\nt:1ms\nout:↓E\n\
         out:↓BSpace\nout:↑BSpace\nout:↓BSpace\nout:↑BSpace\nout:↓BSpace\nout:↑BSpace\n\
         t:1ms\nout:↑C\nout:↑D\nout:↑E\nout:↓L\nt:1ms\nout:↑L",
        result
    );
}

#[test]
fn overlapping_then_nonoverlap_activate_non_overlap() {
    let result = simulate(OVERLAP_CFG, "d:0 d:c u:c d:d d:e t:100 u:d u:e u:0");
    assert_eq!(
        "t:1ms\nout:↓C\nt:1ms\nout:↑C\nt:1ms\nout:↓D\nt:1ms\nout:↓E\n\
         out:↓BSpace\nout:↑BSpace\nout:↓BSpace\nout:↑BSpace\nout:↓BSpace\nout:↑BSpace\n\
         t:1ms\nout:↑D\nout:↑E\nout:↓M\nt:1ms\nout:↑M",
        result
    );
}

#[test]
fn overlapping_then_overlap_activate_overlap1() {
    let result = simulate(OVERLAP_CFG, "d:0 d:c d:d d:f d:g t:100");
    assert_eq!(
        "t:1ms\nout:↓C\nt:1ms\nout:↓D\nt:1ms\nout:↓F\nt:1ms\nout:↓G\n\
         out:↓BSpace\nout:↑BSpace\nout:↓BSpace\nout:↑BSpace\nout:↓BSpace\nout:↑BSpace\nout:↓BSpace\nout:↑BSpace\n\
         t:1ms\nout:↑C\nout:↑D\nout:↑F\nout:↑G\nout:↓N\nt:1ms\nout:↑N",
        result
    );
}

#[test]
fn overlapping_then_overlap_activate_overlap2() {
    let result = simulate(OVERLAP_CFG, "d:0 d:c d:d u:c u:d d:f d:g t:100");
    assert_eq!(
        "t:1ms\nout:↓C\nt:1ms\nout:↓D\nt:1ms\nout:↑C\nt:1ms\nout:↑D\nt:1ms\nout:↓F\nt:1ms\nout:↓G\n\
         out:↓BSpace\nout:↑BSpace\nout:↓BSpace\nout:↑BSpace\nout:↓BSpace\nout:↑BSpace\nout:↓BSpace\nout:↑BSpace\n\
         t:1ms\nout:↑F\nout:↑G\nout:↓N\nt:1ms\nout:↑N",
        result
    );
}

#[test]
fn overlapping_then_overlap_activate_overlap3() {
    let result = simulate(OVERLAP_CFG, "d:0 d:c d:d u:c u:d t:10 d:f d:g t:100");
    assert_eq!(
        "t:1ms\nout:↓C\nt:1ms\nout:↓D\nt:1ms\nout:↑C\nt:1ms\nout:↑D\nt:6ms\nout:↓F\nt:1ms\nout:↓G\n\
         out:↓BSpace\nout:↑BSpace\nout:↓BSpace\nout:↑BSpace\nout:↓BSpace\nout:↑BSpace\nout:↓BSpace\nout:↑BSpace\n\
         t:1ms\nout:↑F\nout:↑G\nout:↓N\nt:1ms\nout:↑N",
        result
    );
}

#[test]
fn overlapping_then_overlap_activate_nonoverlap() {
    let result = simulate(OVERLAP_CFG, "d:0 d:c d:d u:c u:d t:10 d:f u:f d:g t:100");
    assert_eq!(
        "t:1ms\nout:↓C\nt:1ms\nout:↓D\nt:1ms\nout:↑C\nt:1ms\nout:↑D\nt:6ms\nout:↓F\nt:1ms\nout:↑F\nt:1ms\nout:↓G\n\
         out:↓BSpace\nout:↑BSpace\nout:↓BSpace\nout:↑BSpace\nout:↓BSpace\nout:↑BSpace\nout:↓BSpace\nout:↑BSpace\n\
         t:1ms\nout:↑G\nout:↓O\nt:1ms\nout:↑O",
        result
    );
}

#[test]
fn non_overlapping_then_overlap_activate_overlap() {
    let result = simulate(OVERLAP_CFG, "d:0 d:c u:c d:d u:d d:f d:g t:100");
    assert_eq!(
        "t:1ms\nout:↓C\nt:1ms\nout:↑C\nt:1ms\nout:↓D\nt:1ms\nout:↑D\nt:1ms\nout:↓F\nt:1ms\nout:↓G\n\
         out:↓BSpace\nout:↑BSpace\nout:↓BSpace\nout:↑BSpace\nout:↓BSpace\nout:↑BSpace\nout:↓BSpace\nout:↑BSpace\n\
         t:1ms\nout:↑F\nout:↑G\nout:↓P\nt:1ms\nout:↑P",
        result
    );
}

#[test]
fn non_overlapping_then_overlap_activate_nothing() {
    let result = simulate(OVERLAP_CFG, "d:0 d:c u:c d:d u:d d:f u:f d:g t:100");
    assert_eq!(
        "t:1ms\nout:↓C\nt:1ms\nout:↑C\nt:1ms\nout:↓D\nt:1ms\nout:↑D\nt:1ms\nout:↓F\nt:1ms\nout:↑F\nt:1ms\nout:↓G",
        result
    );
}

/* BUG: chorded_hidden_delay_type
 *
 * Enable this test when fixing.
 *
 * Backtracking currently destroys information about held modifiers before finally outputting the
 * invalid sequence characters. There is also no logic to keep modifier keys held for the
 * appropriate duration according to the modifier bits information, even if the information was
 * preserved. Seems like a complicated low-value edge-case bug to fix so for now will just document
 * it... Nobody has reported it yet anyway. And visible-backspaced seems preferable in most cases
 * anyway.
#[test]
fn chorded_keys_hidden_delaytype() {
    let result = simulate(
        "(defcfg sequence-input-mode hidden-delay-type)
         (defsrc 0)
         (deflayer base sldr)
         (defvirtualkeys s1 z)
         (defseq s1 (S-(a b)))
        ",
        "d:0 u:0 d:lsft t:50 d:a d:b t:50 u:lsft u:a u:b t:500
         d:0 u:0 d:rsft t:50 d:a d:b t:50 u:rsft u:a u:b t:500
         d:0 u:0 d:rsft t:50 d:a u:rsft t:50 d:b u:a u:b t:500",
    );
    assert_eq!(
        "",
        result
    );
}
*/

#[test]
fn noerase() {
    let result = simulate(
        "(defcfg sequence-input-mode visible-backspaced)
         (defsrc)
         (deflayermap (base)
           0 sldr
           u (t! maybe-noerase u)
         )
         (deftemplate maybe-noerase (char)
            (multi
             (switch
              ((key-history ' 1)) (sequence-noerase 1) fallthrough
              () $char break
            ))
         )
         (defvirtualkeys s1 z)
         (defseq s1 (' u))
        ",
        "d:0 u:0 d:' t:50 d:u t:500",
    )
    .no_time()
    .to_ascii();
    assert_eq!(
        "dn:Quote dn:U dn:BSpace up:BSpace up:Quote up:U dn:Z up:Z",
        result,
    );
}

#[test]
fn tap_hold_pending() {
    let result = simulate(
        "
(defalias md     (tap-hold 200 200 s S-s))
(defsrc s d j)
(deflayer base @md d sldr)
(deffakekeys _u  (unicode μ))
(defseq _u     (s))
        ",
        "
d:KeyJ t:10 u:KeyJ t:10
d:KeyS t:10 u:KeyS t:10 d:KeyD t:10 u:KeyD t:10

d:KeyJ t:10 u:KeyJ t:10
d:KeyS t:10 d:KeyD t:10 u:KeyS t:10 u:KeyD t:10",
    )
    .no_time()
    .no_releases()
    .to_ascii();
    assert_eq!("outU:μ dn:D outU:μ dn:D", result,);
}

#[cfg(feature = "tcp_server")]
mod tcp_seq_state {
    use super::*;
    use kanata_tcp_protocol::ServerMessage;

    const CFG: &str = "
        (defcfg danger-tcp-allow-keylogging yes sequence-timeout 100)
        (defsrc 0 1)
        (deflayer base sldr scnl)
        (defvirtualkeys s1 z s2 y s3 x s4 w)
        (defseq s1 (g r) s2 (g t) s3 (S-(a b)) s4 (c d))
    ";
    const START: &str = r#"Started [] ["S-a", "c", "g"]"#;
    const G: &str = r#"Advanced [g] ["r", "t"]"#;

    /// Drive the same engine across changes in subscription. A bare key is a tap.
    fn play(k: &mut Kanata, input: &str) -> Vec<String> {
        let (tx, rx) = std::sync::mpsc::sync_channel(32);
        let tx = Some(tx);
        for step in input.split_whitespace() {
            if let Some(ms) = step.strip_prefix("t:") {
                k.tick_ms(ms.parse().unwrap(), &tx).unwrap();
                continue;
            }
            let (key, values): (_, &[_]) = match step.split_once(':') {
                Some(("d", key)) => (key, &[KeyValue::Press]),
                Some(("u", key)) => (key, &[KeyValue::Release]),
                Some(("r", key)) => (key, &[KeyValue::Repeat]),
                _ => (step, &[KeyValue::Press, KeyValue::Release]),
            };
            for &value in values {
                k.handle_input_event(&KeyEvent::new(str_to_oscode(key).unwrap(), value))
                    .unwrap();
                k.tick_ms(4, &tx).unwrap();
            }
        }
        rx.try_iter()
            .map(|msg| match msg {
                ServerMessage::SeqState {
                    phase,
                    prefix,
                    next_keys,
                    ..
                } => {
                    format!("{phase:?} [{prefix}] {next_keys:?}")
                }
                ServerMessage::LayerChange { new } => format!("Layer {new}"),
                other => panic!("unexpected notification {other:?}"),
            })
            .collect()
    }

    #[test]
    fn browsing_keeps_authored_controls_and_chords() {
        let _guard = cfg_parse_guard();
        let cfg = CFG.replace("(c d)", "(down ret)");
        let mut k = Kanata::new_from_str(&cfg, Default::default()).unwrap();
        k.set_host_allows_keylogging(true);
        let _client = k.seq_notifications.subscribe();
        let _menu = k.subscribe_sequence_menu();
        assert_eq!(
            play(&mut k, "0 down ret").last().unwrap(),
            "Completed [down enter] []"
        );
        assert_eq!(
            play(&mut k, "0 d:lsft a b u:lsft").last().unwrap(),
            "Completed [S-a S-b] []"
        );
        let cfg = CFG.replace("(c d)", "(O-(c d))");
        let mut k = Kanata::new_from_str(&cfg, Default::default()).unwrap();
        k.set_host_allows_keylogging(true);
        let _client = k.seq_notifications.subscribe();
        let _menu = k.subscribe_sequence_menu();
        assert_eq!(
            play(&mut k, "0 d:c d:d u:d u:c").last().unwrap(),
            "Completed [c d] []"
        );
    }

    #[test]
    fn browsing_stops_on_disconnect_and_consumes_its_own_releases() {
        let _guard = cfg_parse_guard();
        let mut k = Kanata::new_from_str(CFG, Default::default()).unwrap();
        k.set_host_allows_keylogging(true);
        let _client = k.seq_notifications.subscribe();
        let menu = k.subscribe_sequence_menu();
        assert_eq!(play(&mut k, "0 g d:down r:down"), [START, G, G, G]);
        assert_eq!(k.seq_notifications.menu.cursor().unwrap().selected, Some(1));
        drop(menu);
        assert_eq!(play(&mut k, "u:down esc"), ["Cancelled [] []"]);
        assert!(
            !k.seq_notifications
                .menu
                .owns(str_to_oscode("down").unwrap())
        );
        let _menu = k.subscribe_sequence_menu();
        assert_eq!(
            play(&mut k, "0 g up left right"),
            [START, G, G, r#"Advanced [] ["S-a", "c", "g"]"#, G]
        );
        k.set_host_allows_keylogging(false);
        assert!(!k.seq_notifications.menu.subscribed());
        assert_eq!(play(&mut k, "down"), ["Cancelled [] []"]);
    }

    #[test]
    fn disconnected_browsing_cannot_extend_the_normal_timeout() {
        let _guard = cfg_parse_guard();
        let mut k = Kanata::new_from_str(CFG, Default::default()).unwrap();
        k.set_host_allows_keylogging(true);
        let _client = k.seq_notifications.subscribe();
        let menu = k.subscribe_sequence_menu();
        assert_eq!(play(&mut k, "0 g down t:110"), [START, G, G]);
        drop(menu);
        assert_eq!(play(&mut k, "t:110"), ["TimedOut [g] []"]);

        let _menu = k.subscribe_sequence_menu();
        assert_eq!(play(&mut k, "0 g up t:110"), [START, G, G]);
        k.set_host_allows_keylogging(false);
        assert_eq!(play(&mut k, "t:110"), ["TimedOut [g] []"]);
    }

    #[test]
    fn destination_actions_win_and_expiry_ends_the_session() {
        let _guard = cfg_parse_guard();
        let cfg = "
            (defsrc 0 down h)
            (deflayer base (sequence 100 hidden-suppressed) down h)
            (deflayer nav XX b left)
            (defvirtualkeys kp-seq-test (one-shot-press 90 (layer-while-held nav)))
            (defseq kp-seq-test (g r))
        ";
        let mut k = Kanata::new_from_str(cfg, Default::default()).unwrap();
        k.set_host_allows_keylogging(true);
        let _client = k.seq_notifications.subscribe();
        let _menu = k.subscribe_sequence_menu();
        let opened = play(&mut k, "0 g r");
        assert_eq!(opened[2], r#"Advanced [g r] ["down", "h"]"#);
        assert_eq!(opened[3], "Layer nav");
        assert_eq!(play(&mut k, "t:110"), ["TimedOut [g r] []", "Layer base"]);
        assert_eq!(play(&mut k, "0 g r"), opened);
        assert_eq!(play(&mut k, "up t:110"), [opened[2].as_str()]);
        drop(_menu);
        // Losing the UI cannot leave a 30 second one-shot behind.
        assert_eq!(play(&mut k, "t:110"), ["TimedOut [g r] []", "Layer base"]);
        let _menu = k.subscribe_sequence_menu();
        assert_eq!(play(&mut k, "0 g r"), opened);
        assert_eq!(
            play(&mut k, "down t:20"),
            ["Completed [g r] []", "Layer base"]
        );
        assert_eq!(play(&mut k, "0 g r"), opened);
        assert_eq!(
            play(&mut k, "up t:110 left esc"),
            [
                r#"Advanced [g r] ["down", "h"]"#,
                r#"Advanced [g] ["r"]"#,
                "Layer base",
                "Cancelled [g] []"
            ]
        );
    }

    #[test]
    fn progress_rearm_and_termination() {
        let _guard = cfg_parse_guard();
        let mut k = Kanata::new_from_str(CFG, Default::default()).unwrap();
        let _client = k.seq_notifications.subscribe();
        assert_eq!(play(&mut k, "0 g r"), [START, G, "Completed [g r] []"]);
        assert_eq!(play(&mut k, "0 x"), [START, "Cancelled [] []"]);
        assert_eq!(
            play(&mut k, "0 g 0 1"),
            [START, G, START, "Cancelled [] []"]
        );
        assert_eq!(play(&mut k, "0 g 1"), [START, G, "Cancelled [g] []"]);
        assert_eq!(play(&mut k, "0 g t:120"), [START, G, "TimedOut [g] []"]);
    }

    #[test]
    fn always_on_starts_on_the_first_key() {
        let _guard = cfg_parse_guard();
        let cfg = CFG.replace("(defcfg", "(defcfg sequence-always-on yes");
        let mut k = Kanata::new_from_str(&cfg, Default::default()).unwrap();
        let _client = k.seq_notifications.subscribe();
        // The virtual output z is itself a new key in always-on mode.
        assert_eq!(
            play(&mut k, "g r"),
            [START, G, "Completed [g r] []", START, "Cancelled [] []"]
        );
    }

    #[test]
    fn chord_opener_narrows_the_hints_without_adding_a_label() {
        let _guard = cfg_parse_guard();
        let mut k = Kanata::new_from_str(CFG, Default::default()).unwrap();
        let _client = k.seq_notifications.subscribe();
        assert_eq!(
            play(&mut k, "0 d:lsft a b u:lsft"),
            [
                START,
                r#"Advanced [] ["S-a"]"#,
                r#"Advanced [S-a] ["S-b"]"#,
                "Completed [S-a S-b] []"
            ]
        );
    }

    #[test]
    fn overlap_completes_on_release_once() {
        let _guard = cfg_parse_guard();
        let cfg = CFG.replace("(c d)", "(O-(c d))");
        let mut k = Kanata::new_from_str(&cfg, Default::default()).unwrap();
        let _client = k.seq_notifications.subscribe();
        let events = play(&mut k, "0 d:d d:c u:d u:c");
        assert_eq!(events.last().unwrap(), "Completed [d c] []");
        assert_eq!(
            events.iter().filter(|e| e.starts_with("Completed")).count(),
            1
        );
        assert!(
            k.kbd_out
                .outputs
                .events
                .join("\n")
                .to_ascii()
                .contains("dn:W")
        );
    }

    #[test]
    fn standard_and_overlap_next_keys_share_a_prefix() {
        let _guard = cfg_parse_guard();
        let cfg = CFG.replace("(c d)", "(O-(c d)) s1 (d g)");
        let mut k = Kanata::new_from_str(&cfg, Default::default()).unwrap();
        let _client = k.seq_notifications.subscribe();
        // Holding d allows both matches. Releasing it rules out the chord.
        let events = play(&mut k, "0 d:d");
        assert_eq!(&events[1..], [r#"Advanced [d] ["c", "g"]"#]);
        assert_eq!(play(&mut k, "u:d"), [r#"Advanced [d] ["g"]"#]);
        assert_eq!(play(&mut k, "g"), ["Completed [d g] []"]);
    }

    #[test]
    fn releasing_overlap_keeps_only_the_valid_continuations() {
        let _guard = cfg_parse_guard();
        let cfg = CFG.replace("(c d)", "(O-(c d) e) s1 (O-(c d f))");
        let mut k = Kanata::new_from_str(&cfg, Default::default()).unwrap();
        let _client = k.seq_notifications.subscribe();
        let events = play(&mut k, "0 d:c d:d");
        assert_eq!(events.last().unwrap(), r#"Advanced [c d] ["e", "f"]"#);
        assert_eq!(play(&mut k, "u:c u:d"), [r#"Advanced [c d] ["e"]"#]);
        assert_eq!(play(&mut k, "e"), ["Completed [c d e] []"]);
    }

    #[test]
    fn next_keys_follow_backtracking_without_exposing_later_steps() {
        let _guard = cfg_parse_guard();
        let cfg = CFG.replace("(g r)", "(a b c)").replace("(g t)", "(b g h)");
        let mut k = Kanata::new_from_str(&cfg, Default::default()).unwrap();
        let _client = k.seq_notifications.subscribe();
        assert_eq!(
            play(&mut k, "0 a b g h"),
            [
                r#"Started [] ["S-a", "a", "b", "c"]"#,
                r#"Advanced [a] ["b"]"#,
                r#"Advanced [a b] ["c"]"#,
                r#"Advanced [b g] ["h"]"#,
                "Completed [b g h] []"
            ]
        );
    }

    #[test]
    fn next_keys_merge_duplicate_labels_from_both_paths() {
        let _guard = cfg_parse_guard();
        let cfg = CFG.replace("(c d)", "(O-(c d)) s1 (d c)");
        let mut k = Kanata::new_from_str(&cfg, Default::default()).unwrap();
        let _client = k.seq_notifications.subscribe();
        assert_eq!(
            play(&mut k, "0 d:d"),
            [
                r#"Started [] ["S-a", "c", "d", "g"]"#,
                r#"Advanced [d] ["c"]"#
            ]
        );
    }

    #[test]
    fn successive_overlaps_reveal_only_the_current_group() {
        let _guard = cfg_parse_guard();
        let cfg = "(defcfg danger-tcp-allow-keylogging yes)
            (defsrc 0)(deflayer base sldr)(defvirtualkeys v z)
            (defseq v (O-(a b c d e f) O-(g h)))";
        let mut k = Kanata::new_from_str(cfg, Default::default()).unwrap();
        let _client = k.seq_notifications.subscribe();
        assert_eq!(
            play(&mut k, "0 d:f d:a d:e d:b d:c d:d"),
            [
                r#"Started [] ["a", "b", "c", "d", "e", "f"]"#,
                r#"Advanced [f] ["a", "b", "c", "d", "e"]"#,
                r#"Advanced [f a] ["b", "c", "d", "e"]"#,
                r#"Advanced [f a e] ["b", "c", "d"]"#,
                r#"Advanced [f a e b] ["c", "d"]"#,
                r#"Advanced [f a e b c] ["d"]"#,
                r#"Advanced [f a e b c d] ["g", "h"]"#,
            ]
        );
        let tail = play(&mut k, "u:f u:a u:e u:b u:c u:d d:h d:g u:h u:g");
        assert_eq!(tail.last().unwrap(), "Completed [f a e b c d h g] []");
        assert!(
            tail.iter()
                .any(|e| e == r#"Advanced [f a e b c d h] ["g"]"#)
        );
    }

    #[test]
    fn host_grant_after_parsing_and_revocation_apply_to_the_session() {
        let _guard = cfg_parse_guard();
        let cfg = CFG.replace("danger-tcp-allow-keylogging yes", "");
        let mut k = Kanata::new_from_str(&cfg, Default::default()).unwrap();
        let _client = k.seq_notifications.subscribe();
        assert!(play(&mut k, "0 g r").is_empty());
        k.set_host_allows_keylogging(true);
        assert_eq!(play(&mut k, "0 g"), [START, G]);
        k.set_host_allows_keylogging(false);
        assert!(play(&mut k, "r 0 g").is_empty());
        k.set_host_allows_keylogging(true);
        assert!(play(&mut k, "r").is_empty());
        assert_eq!(play(&mut k, "0 g t"), [START, G, "Completed [g t] []"]);
    }

    #[test]
    fn first_subscriber_waits_for_a_fresh_leader() {
        let _guard = cfg_parse_guard();
        let mut k = Kanata::new_from_str(CFG, Default::default()).unwrap();
        assert!(play(&mut k, "0 g").is_empty());
        let first = k.seq_notifications.subscribe();
        assert!(play(&mut k, "r").is_empty());
        let second = k.seq_notifications.subscribe();
        assert_eq!(play(&mut k, "0 g"), [START, G]);
        drop(first);
        assert_eq!(play(&mut k, "t"), ["Completed [g t] []"]);
        assert_eq!(play(&mut k, "0 g"), [START, G]);
        drop(second);
        let new_client = k.seq_notifications.subscribe();
        assert!(play(&mut k, "r").is_empty());
        assert_eq!(play(&mut k, "0 g r"), [START, G, "Completed [g r] []"]);
        drop(new_client);
        assert!(play(&mut k, "0 g r").is_empty());
    }

    #[test]
    fn reload_updates_permission_and_next_keys_for_existing_subscribers() {
        let _guard = cfg_parse_guard();
        let mut k = Kanata::new_from_str(CFG, Default::default()).unwrap();
        let _client = k.seq_notifications.subscribe();
        assert_eq!(play(&mut k, "0 g"), [START, G]);

        let dir = std::env::temp_dir().join(format!(
            "kanata-seqstate-reload-{}-{:?}",
            std::process::id(),
            std::thread::current().id(),
        ));
        let reload = |k: &mut Kanata, cfg: &str| {
            std::fs::create_dir(&dir).unwrap();
            let path = dir.join("seq.kbd");
            std::fs::write(&path, cfg).unwrap();
            k.cfg_paths = vec![path.clone()];
            let result = k.do_live_reload(&None);
            std::fs::remove_file(path).unwrap();
            std::fs::remove_dir(&dir).unwrap();
            result.unwrap();
        };
        reload(&mut k, &CFG.replace("danger-tcp-allow-keylogging yes", ""));
        assert!(!k.allows_keylogging());
        assert!(play(&mut k, "r 0 g r").is_empty());

        k.set_host_allows_keylogging(true);
        reload(
            &mut k,
            &CFG.replace("danger-tcp-allow-keylogging yes", "")
                .replace("(g t)", "(g h)"),
        );
        assert!(k.allows_keylogging());
        assert_eq!(
            play(&mut k, "0 g h"),
            [
                r#"Started [] ["S-a", "c", "g"]"#,
                r#"Advanced [g] ["h", "r"]"#,
                "Completed [g h] []",
            ]
        );
    }
}

const HIDDEN_CFG: &str = "
    (defsrc 0 esc a b)
    (deflayer base (sequence 100 hidden-suppressed) scnl n n)
    (defvirtualkeys out z)
    (defseq out (n p))
    ";

#[test]
fn hidden_sequence_releases() {
    for (input, output) in [
        ("d:n u:n d:p u:p", "dn:Z up:Z"),
        ("d:n d:p t:10 u:p u:n", "dn:Z up:Z"),
        // Two physical keys with the same output, both held at completion.
        ("d:a d:b d:p t:10 u:p u:b u:a", "dn:Z up:Z"),
        ("d:n d:x u:x u:n", ""),
        ("d:n u:n t:110", ""),
        ("d:n t:110 r:n u:n", ""),
        ("d:a d:esc u:esc t:10 r:a u:a", ""),
        // Restart while N is held, then use it again in the new sequence.
        ("d:n d:0 u:0 u:n d:n u:n d:p u:p", "dn:Z up:Z"),
    ] {
        let keys = format!("d:0 u:0 {input} t:10 d:n u:n t:10");
        let actual = simulate(HIDDEN_CFG, &keys).no_time().to_ascii();
        assert_eq!(format!("{output} dn:N up:N").trim(), actual, "{input}");
    }
}

#[test]
fn hidden_sequence_held_modifier() {
    for (input, output) in [
        ("d:n u:n d:p u:p", "dn:LShift dn:Z up:Z dn:F up:F up:LShift"),
        ("d:n d:esc u:esc u:n", "dn:LShift dn:F up:F up:LShift"),
        ("d:n t:110 u:n", "dn:LShift dn:F up:F up:LShift"),
    ] {
        let keys = format!("d:lsft d:0 u:0 {input} t:10 d:f u:f u:lsft t:10");
        assert_eq!(
            output,
            simulate(HIDDEN_CFG, &keys).no_time().to_ascii(),
            "{input}"
        );
    }
    // Releasing an unrelated modifier during matching must still reach the OS.
    let early_up = "d:lsft d:0 u:0 d:n u:lsft u:n d:p u:p t:10";
    assert_eq!(
        "dn:LShift up:LShift dn:Z up:Z",
        simulate(HIDDEN_CFG, early_up).no_time().to_ascii(),
    );
}

#[test]
fn hidden_sequence_repeat_after_timeout() {
    let keys = "d:f d:0 u:0 d:n t:140 r:n r:f t:10 u:n u:f t:10";
    assert_eq!(
        "dn:F dn:F up:F",
        simulate(HIDDEN_CFG, keys).no_time().to_ascii()
    );
}

#[test]
fn hidden_sequence_chords() {
    for (sequence, input) in [
        ("S-(n p)", "d:lsft d:n u:n d:p u:p u:lsft"),
        ("S-(n p)", "d:rsft d:n u:n d:p u:p u:rsft"),
        ("O-(n p)", "d:n d:p u:p u:n"),
        ("O-(n p) f", "d:n d:p u:p u:n d:f u:f"),
    ] {
        let cfg = HIDDEN_CFG.replace("(n p)", &format!("({sequence})"));
        let keys = format!("d:0 u:0 {input} t:10");
        assert_eq!(
            "dn:Z up:Z",
            simulate(cfg, keys).no_time().to_ascii(),
            "{sequence}"
        );
    }
}

#[test]
fn hidden_sequence_delay_type() {
    let cfg = HIDDEN_CFG.replace("hidden-suppressed", "hidden-delay-type");
    for (input, output) in [
        ("d:n u:n d:p u:p", "dn:Z up:Z"),
        ("d:n d:x u:x u:n", "dn:N up:N dn:X up:X"),
        ("d:n d:esc u:esc u:n", "dn:N up:N"),
        ("d:n t:110 r:n u:n", "dn:N up:N"),
    ] {
        let keys = format!("d:0 u:0 {input} t:10");
        assert_eq!(
            output,
            simulate(&cfg, &keys).no_time().to_ascii(),
            "{input}"
        );
    }
}

#[test]
fn hidden_sequence_output_reuses_held_input() {
    let cfg = HIDDEN_CFG.replace("out z", "out C-p");
    let keys = "d:0 u:0 d:n u:n d:p t:20 u:p t:10";
    assert_eq!(
        "dn:LCtrl dn:P up:LCtrl up:P",
        simulate(cfg.as_str(), keys).no_time().to_ascii()
    );
}

#[test]
fn hidden_sequence_uses_the_actual_shift_key() {
    let cfg = HIDDEN_CFG.replace("(n p)", "(S-(n p))");
    // Right Shift matches the same chord as Left Shift. Only the former
    // belongs to this sequence, so Left Shift must still be down for F.
    assert_eq!(
        "dn:LShift dn:Z up:Z dn:F up:F up:LShift",
        simulate(
            cfg.as_str(),
            "d:lsft d:0 u:0 d:rsft d:n u:n d:p u:p t:10 u:rsft d:f u:f u:lsft t:10",
        )
        .no_time()
        .to_ascii(),
    );
    // A right modifier can also be part of the action.
    let cfg = cfg.replace("out z", "out RS-p");
    assert_eq!(
        "dn:RShift dn:P up:RShift up:P",
        simulate(
            cfg.as_str(),
            "d:0 u:0 d:rsft d:n u:n d:p t:10 u:p u:rsft t:10"
        )
        .no_time()
        .to_ascii(),
    );
}

#[test]
fn hidden_sequence_always_on_does_not_retrigger_itself() {
    let cfg = "
        (defcfg sequence-always-on yes sequence-input-mode hidden-suppressed)
        (defsrc n b)
        (deflayer base n b)
        (defvirtualkeys same n next (unicode x))
        (defseq same (n) next (b))
        ";
    // A self-mapping must not keep injecting itself ahead of B in the queue.
    assert_eq!(
        "outU:x",
        simulate(cfg, "d:n u:n t:30 d:b u:b t:10").no_time()
    );
}

#[test]
fn hidden_sequence_output_reuses_override() {
    let cfg = "
        (defsrc 0 a)
        (deflayer base (sequence 100 hidden-suppressed) a)
        (defoverrides (a) (n))
        (defvirtualkeys out C-n)
        (defseq out (n))
        ";
    let keys = "d:0 u:0 d:a t:30 u:a t:20 d:f u:f t:10";
    assert_eq!(
        "dn:LCtrl dn:N up:LCtrl up:N dn:F up:F",
        simulate(cfg, keys).no_time().to_ascii(),
    );
}
