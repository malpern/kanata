//! Leader progress is derived from the engine's existing matches. No second
//! sequence state machine and no pending transitions to drain on idle ticks.
use super::{HashMap, Sender};
use kanata_keyberon::key_code::KeyCode;
use kanata_parser::cfg::KeySeqsToFKeys;
use kanata_parser::keys::OsCode;
use kanata_parser::sequences::{KEY_OVERLAP_MARKER, MASK_KEYCODES, mod_mask_for_keycode};
use kanata_tcp_protocol::{SeqPhase, ServerMessage};
use std::sync::{Arc, Weak};

/// Borrow the matcher's buffers until we know that a client wants this event.
pub(crate) enum SeqEvent<'a> {
    Started,
    Advanced(&'a [u16], &'a [u16]),
    Completed(&'a [u16]),
    Cancelled(&'a [u16]),
    TimedOut(&'a [u16]),
}

#[derive(Default)]
pub(crate) struct SeqNotifications {
    // Only subscribed connections own strong references. Replacement, EOF,
    // and failed broadcasts all drop the old connection's interest.
    clients: Weak<()>,
    tracking: bool,
    // Derived from defseq only, shared with the bounded notification queue.
    candidates: HashMap<Vec<u16>, Arc<[String]>>,
}

impl SeqNotifications {
    pub(crate) fn subscribe(&mut self) -> Arc<()> {
        self.clients.upgrade().unwrap_or_else(|| {
            // A new group must not inherit an earlier partial sequence.
            self.tracking = false;
            let clients = Arc::new(());
            self.clients = Arc::downgrade(&clients);
            clients
        })
    }

    pub(crate) fn reload(&mut self) {
        self.tracking = false;
        self.candidates = HashMap::default();
    }

    pub(crate) fn send(
        &mut self,
        tx: &Option<Sender<ServerMessage>>,
        allowed: bool,
        sequences: &KeySeqsToFKeys,
        event: SeqEvent<'_>,
    ) {
        use SeqEvent::*;
        let Some(tx) = tx
            .as_ref()
            .filter(|_| allowed && self.clients.strong_count() != 0)
        else {
            self.tracking = false;
            return;
        };
        let (phase, prefix, candidates) = match event {
            Started => (SeqPhase::Started, &[][..], self.candidates(sequences, &[])),
            _ if !self.tracking => return,
            Advanced(keys, overlap) => {
                if keys.last().is_some_and(|&key| is_chord_opener(key)) {
                    return;
                }
                // An overlap-only match appends a tentative end marker to the
                // standard path. The open path includes all its continuations.
                let names = if keys.last() == Some(&KEY_OVERLAP_MARKER) {
                    self.candidates(sequences, overlap)
                } else if keys == overlap {
                    self.candidates(sequences, keys)
                } else {
                    // Both paths can still match. Keep a single sorted list.
                    let standard = self.candidates(sequences, keys);
                    let other = self.candidates(sequences, overlap);
                    let mut both = standard.to_vec();
                    both.extend_from_slice(&other);
                    both.sort_unstable();
                    both.dedup();
                    both.into()
                };
                (SeqPhase::Advanced, keys, names)
            }
            Completed(keys) => (SeqPhase::Completed, keys, Arc::default()),
            Cancelled(keys) => (SeqPhase::Cancelled, keys, Arc::default()),
            TimedOut(keys) => (SeqPhase::TimedOut, keys, Arc::default()),
        };
        self.tracking = matches!(phase, SeqPhase::Started | SeqPhase::Advanced);
        if let Err(error) = tx.try_send(ServerMessage::SeqState {
            phase,
            prefix: render_sequence(prefix),
            candidates,
        }) {
            // Never follow a dropped start with an orphaned tail.
            if phase == SeqPhase::Started {
                self.tracking = false;
            }
            log::error!("could not send SeqState event: {error}");
        }
    }

    fn candidates(&mut self, sequences: &KeySeqsToFKeys, prefix: &[u16]) -> Arc<[String]> {
        if let Some(cached) = self.candidates.get(prefix) {
            return Arc::clone(cached);
        }
        let mut names: Vec<_> = sequences
            .keys_with_prefix(prefix)
            .map(|keys| render_sequence(&keys))
            .collect();
        names.sort_unstable();
        names.dedup();
        let names: Arc<[String]> = names.into();
        if !names.is_empty() {
            self.candidates.insert(prefix.to_vec(), Arc::clone(&names));
        }
        names
    }
}

/// Whether `element` is the press of a modifier that starts a chord, e.g. the `lsft` of `S-(a b)`.
/// The config writes the modifier as a prefix of the keys that follow, so it has no name of its
/// own in the rendered sequence.
fn is_chord_opener(element: u16) -> bool {
    OsCode::from_u16(element & MASK_KEYCODES).is_some_and(|osc| {
        let own_mask = mod_mask_for_keycode(KeyCode::from(osc));
        own_mask != 0 && element & own_mask != 0
    })
}

/// Writes sequence keys the way the config does: separated by spaces, with modifiers as
/// `S-`, `C-`, `A-`, `AG-` and `M-` prefixes. Overlap markers are left out.
fn render_sequence(sequence: &[u16]) -> String {
    const MODS: [(KeyCode, &str); 5] = [
        (KeyCode::LShift, "S-"),
        (KeyCode::LCtrl, "C-"),
        (KeyCode::LAlt, "A-"),
        (KeyCode::RAlt, "AG-"),
        (KeyCode::LGui, "M-"),
    ];
    let mut rendered = String::new();
    for &element in sequence {
        // An element without a key is a bare overlap marker.
        let Some(osc) = OsCode::from_u16(element & MASK_KEYCODES).filter(|o| u16::from(*o) != 0)
        else {
            continue;
        };
        if is_chord_opener(element) {
            continue;
        }
        if !rendered.is_empty() {
            rendered.push(' ');
        }
        for (modifier, prefix) in MODS {
            if element & mod_mask_for_keycode(modifier) != 0 {
                rendered.push_str(prefix);
            }
        }
        rendered.push_str(&osc.to_string().to_lowercase());
    }
    rendered
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::sync_channel;

    #[test]
    fn cache_is_lazy_and_reload_discards_the_old_mapping() {
        let mut notifications = SeqNotifications::default();
        let mut sequences = KeySeqsToFKeys::new();
        sequences.insert([u16::from(OsCode::KEY_G)], (0, 0));
        let (sender, rx) = sync_channel(4);
        let tx = Some(sender);
        notifications.send(&tx, true, &sequences, SeqEvent::Started);
        let _client = notifications.subscribe();
        notifications.send(&None, true, &sequences, SeqEvent::Started);
        notifications.send(&tx, false, &sequences, SeqEvent::Started);
        assert!(notifications.candidates.is_empty());
        assert!(rx.try_recv().is_err());

        let read = || match rx.try_recv().unwrap() {
            ServerMessage::SeqState { candidates, .. } => candidates,
            _ => panic!("unexpected message"),
        };
        notifications.send(&tx, true, &sequences, SeqEvent::Started);
        let first = read();
        assert_eq!(&*first, ["g"]);
        notifications.send(&tx, true, &sequences, SeqEvent::Started);
        assert!(Arc::ptr_eq(&first, &read()));

        notifications.reload();
        sequences = KeySeqsToFKeys::new();
        sequences.insert([u16::from(OsCode::KEY_A)], (0, 0));
        notifications.send(&tx, true, &sequences, SeqEvent::TimedOut(&[]));
        assert!(rx.try_recv().is_err());
        notifications.send(&tx, true, &sequences, SeqEvent::Started);
        assert_eq!(&*read(), ["a"]);
    }

    #[test]
    fn full_channel_drops_a_start_and_its_tail_without_blocking() {
        let mut notifications = SeqNotifications::default();
        let sequences = KeySeqsToFKeys::new();
        let _client = notifications.subscribe();
        let (sender, rx) = sync_channel(1);
        sender
            .try_send(ServerMessage::LayerChange { new: "base".into() })
            .unwrap();
        let tx = Some(sender);
        notifications.send(&tx, true, &sequences, SeqEvent::Started);
        assert!(matches!(
            rx.try_recv(),
            Ok(ServerMessage::LayerChange { .. })
        ));
        notifications.send(&tx, true, &sequences, SeqEvent::Cancelled(&[]));
        assert!(rx.try_recv().is_err());
        notifications.send(&tx, true, &sequences, SeqEvent::Started);
        assert!(matches!(
            rx.try_recv(),
            Ok(ServerMessage::SeqState {
                phase: SeqPhase::Started,
                ..
            })
        ));
    }

    #[cfg(all(
        feature = "simulated_output",
        not(any(feature = "simulated_input", feature = "interception_driver"))
    ))]
    #[test]
    fn subscription_interest_follows_successful_replacements_and_removal() {
        use crate::tcp_server::{
            Connection, Connections, Mutex, SEQ_STATE, TcpListener, TcpStream,
        };
        let _guard = crate::tests::CFG_PARSE_LOCK
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let cfg = "(defcfg danger-tcp-allow-keylogging yes) (defsrc a) (deflayer base a)";
        let k = Mutex::new(crate::Kanata::new_from_str(cfg, Default::default()).unwrap());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let _client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (writer, peer) = listener.accept().unwrap();
        let addr = peer.to_string();
        let clients = Connections::default();
        clients.lock().insert(addr.clone(), Connection::new(writer));
        let count = || k.lock().seq_notifications.clients.strong_count();
        let enabled = || {
            clients.lock()[&addr].is_subscribed_to(&ServerMessage::SeqState {
                prefix: String::new(),
                phase: SeqPhase::Started,
                candidates: Arc::default(),
            })
        };
        let replace =
            |options: &[String]| Connection::set_subscriptions(&clients, &addr, &k, options);
        let immediate = || clients.lock()[&addr].stream.nodelay().unwrap();
        assert_eq!(count(), 0);
        assert!(!immediate());
        assert!(replace(&[SEQ_STATE.into(), "invalid".into()]).is_err());
        assert_eq!(count(), 0);
        replace(&[SEQ_STATE.into(), SEQ_STATE.into()]).unwrap();
        assert!(replace(&["invalid".into()]).is_err());
        assert_eq!(count(), 1);
        assert!(enabled());
        assert!(immediate());
        replace(&[]).unwrap();
        assert_eq!(count(), 0);
        assert!(!enabled());
        assert!(!immediate());
        replace(&[SEQ_STATE.into()]).unwrap();
        clients.lock().remove(&addr);
        assert_eq!(count(), 0);
    }
}
