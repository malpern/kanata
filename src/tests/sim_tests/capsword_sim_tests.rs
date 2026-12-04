use super::*;

const CFG: &str = r##"
 (defcfg)
 (defsrc 7 8 9 0)
 (deflayer base
     (caps-word 1000)
     (caps-word-custom 200 (a) (b))
     (caps-word-toggle 1000)
     (caps-word-custom-toggle 200 (a) (b))
 )
"##;

#[test]
fn caps_word_behaves_correctly() {
    let result = simulate(
        CFG,
        "d:7 u:7 d:a u:a d:1 u:1 d:a u:a d:spc u:spc d:a u:a t:1000",
    )
    .no_time();
    assert_eq!(
        "out:↓LShift out:↓A out:↑LShift out:↑A \
         out:↓Kb1 out:↑Kb1 out:↓LShift out:↓A out:↑LShift out:↑A \
         out:↓Space out:↑Space out:↓A out:↑A",
        result
    );
}

#[test]
fn caps_word_custom_behaves_correctly() {
    let result = simulate(
        CFG,
        "d:8 u:8 d:a u:a d:b u:b d:a u:a d:1 u:1 d:a u:a t:1000",
    )
    .no_time();
    assert_eq!(
        "out:↓LShift out:↓A out:↑LShift out:↑A \
         out:↓B out:↑B out:↓LShift out:↓A out:↑LShift out:↑A \
         out:↓Kb1 out:↑Kb1 out:↓A out:↑A",
        result
    );
}

#[test]
fn caps_word_times_out() {
    let result = simulate(CFG, "d:7 u:7 d:a u:a t:500 d:a u:a t:1001 d:a u:a t:10").no_time();
    assert_eq!(
        "out:↓LShift out:↓A out:↑LShift out:↑A \
         out:↓LShift out:↓A out:↑LShift out:↑A \
         out:↓A out:↑A",
        result
    );
}

#[test]
fn caps_word_custom_times_out() {
    let result = simulate(CFG, "d:8 u:8 d:a u:a t:100 d:a u:a t:201 d:a u:a t:10").no_time();
    assert_eq!(
        "out:↓LShift out:↓A out:↑LShift out:↑A \
         out:↓LShift out:↓A out:↑LShift out:↑A \
         out:↓A out:↑A",
        result
    );
}

#[test]
fn caps_word_does_not_toggle() {
    let result = simulate(CFG, "d:7 u:7 d:a u:a t:100 d:7 u:7 t:100 d:a u:a t:10").no_time();
    assert_eq!(
        "out:↓LShift out:↓A out:↑LShift out:↑A \
         out:↓LShift out:↓A out:↑LShift out:↑A",
        result
    );
}

#[test]
fn caps_word_custom_does_not_toggle() {
    let result = simulate(CFG, "d:8 u:8 d:a u:a t:100 d:8 u:8 t:100 d:a u:a t:10").no_time();
    assert_eq!(
        "out:↓LShift out:↓A out:↑LShift out:↑A \
         out:↓LShift out:↓A out:↑LShift out:↑A",
        result
    );
}

#[test]
fn caps_word_toggle_does_toggle() {
    let result = simulate(CFG, "d:9 u:9 d:a u:a t:100 d:9 u:9 t:100 d:a u:a t:10").no_time();
    assert_eq!(
        "out:↓LShift out:↓A out:↑LShift out:↑A \
         out:↓A out:↑A",
        result
    );
}

#[test]
fn caps_word_custom_toggle_does_toggle() {
    let result = simulate(CFG, "d:0 u:0 d:a u:a t:100 d:0 u:0 t:100 d:a u:a t:10").no_time();
    assert_eq!(
        "out:↓LShift out:↓A out:↑LShift out:↑A \
         out:↓A out:↑A",
        result
    );
}

#[cfg(feature = "tcp_server")]
#[test]
fn caps_word_reports_on_and_off_to_clients() {
    use kanata_tcp_protocol::ServerMessage;

    init_log();
    let _lk = match CFG_PARSE_LOCK.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    let mut k = Kanata::new_from_str(CFG, Default::default()).expect("failed to parse cfg");
    let (tx, rx) = std::sync::mpsc::sync_channel(64);
    let tx = Some(tx);
    let press = |k: &mut Kanata, key: &str, value: KeyValue| {
        k.handle_input_event(&KeyEvent::new(str_to_oscode(key).unwrap(), value))
            .unwrap();
        for _ in 0..5 {
            let _ = k.tick_ms(1, &tx);
        }
    };
    let reported = |rx: &std::sync::mpsc::Receiver<ServerMessage>| -> Vec<bool> {
        rx.try_iter()
            .filter_map(|m| match m {
                ServerMessage::CapsWordChanged { active } => Some(active),
                _ => None,
            })
            .collect()
    };

    // Turned on by the trigger, kept on by a listed key, ended by an unlisted one.
    press(&mut k, "0", KeyValue::Press);
    press(&mut k, "0", KeyValue::Release);
    press(&mut k, "a", KeyValue::Press);
    press(&mut k, "a", KeyValue::Release);
    assert_eq!(vec![true], reported(&rx));
    press(&mut k, "1", KeyValue::Press);
    press(&mut k, "1", KeyValue::Release);
    assert_eq!(vec![false], reported(&rx));

    // Ended by its timeout.
    press(&mut k, "0", KeyValue::Press);
    press(&mut k, "0", KeyValue::Release);
    for _ in 0..300 {
        let _ = k.tick_ms(1, &tx);
    }
    assert_eq!(vec![true, false], reported(&rx));

    // Ended early by pressing the toggle again.
    press(&mut k, "0", KeyValue::Press);
    press(&mut k, "0", KeyValue::Release);
    press(&mut k, "0", KeyValue::Press);
    press(&mut k, "0", KeyValue::Release);
    assert_eq!(vec![true, false], reported(&rx));
}
