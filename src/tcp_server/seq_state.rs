//! Leader progress is derived from the engine's existing matches. No second
//! sequence state machine and no pending transitions to drain on idle ticks.
use super::{HashMap, Sender};
use crate::kanata::sequence_menu as menu;
use kanata_keyberon::key_code::KeyCode;
use kanata_parser::cfg::KeySeqsToFKeys;
use kanata_parser::keys::OsCode;
use kanata_parser::sequences::{KEY_OVERLAP_MARKER, MASK_KEYCODES, mod_mask_for_keycode};
use kanata_tcp_protocol::{SeqPhase, ServerMessage};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Weak};

/// Borrow the matcher's buffers until we know that a client wants this event.
pub(crate) enum SeqEvent<'a> {
    Started(u16),
    Leader(u16),
    Advanced(&'a [u16], &'a [u16], u16),
    Cursor(&'a [u16], u16),
    Completed(&'a [u16]),
    Cancelled(&'a [u16]),
    TimedOut(&'a [u16]),
}

// Sequence notifications share the asynchronous queue with other events.
// A subscription starts at the next leader, even if an old start is queued.
#[derive(Default)]
pub(crate) struct Clients {
    latest: AtomicU64,
    invalidated: AtomicU64,
}

pub(super) struct Subscription {
    clients: Arc<Clients>,
    after: u64,
}

impl Clients {
    // Called with the connection registry locked, so dispatch cannot miss
    // a start between taking this snapshot and installing the subscription.
    pub(super) fn join(self: Arc<Self>) -> Subscription {
        Subscription {
            after: self.latest.load(Ordering::Relaxed),
            clients: self,
        }
    }
}

impl Subscription {
    pub(super) fn accepts(&self, id: u64) -> bool {
        id > self.after && id > self.clients.invalidated.load(Ordering::Relaxed)
    }
}

// Count both the stored prefix elements and the displayed keys. A large
// configuration can outgrow this budget without losing any choices.
const CACHE_BUDGET: usize = 256;

#[derive(Default)]
pub(crate) struct SeqNotifications {
    // Only subscribed connections own strong references. Replacement, EOF,
    // and failed broadcasts all drop the old connection's interest.
    clients: Weak<Clients>,
    sequence_id: u64,
    tracking: bool,
    pub(crate) menu: menu::SequenceMenu,
    // All distinct encoded elements, before expanding overlapping chords.
    pub(crate) keys: Box<[u16]>,
    hints: HashMap<Vec<u16>, Arc<[String]>>,
    cached_elements: usize,
}

impl SeqNotifications {
    pub(crate) fn new(keys: Box<[u16]>) -> Self {
        Self {
            keys,
            ..Self::default()
        }
    }

    pub(crate) fn subscribe(&mut self) -> Arc<Clients> {
        self.clients.upgrade().unwrap_or_else(|| {
            // A new group must not inherit an earlier partial sequence.
            self.tracking = false;
            let clients = Arc::new(Clients {
                latest: AtomicU64::new(self.sequence_id),
                ..Default::default()
            });
            self.clients = Arc::downgrade(&clients);
            clients
        })
    }

    pub(crate) fn invalidate(&mut self) {
        self.menu.close();
        self.tracking = false;
        if let Some(clients) = self.clients.upgrade() {
            clients
                .invalidated
                .store(self.sequence_id, Ordering::Relaxed);
        }
    }

    pub(crate) fn reload(&mut self, keys: Box<[u16]>) {
        self.invalidate();
        self.keys = keys;
        self.hints = HashMap::default();
        self.cached_elements = 0;
    }

    pub(crate) fn send(
        &mut self,
        tx: &Option<Sender<ServerMessage>>,
        allowed: bool,
        sequences: &KeySeqsToFKeys,
        event: SeqEvent<'_>,
    ) {
        use SeqEvent::*;
        let Some((tx, clients)) = tx.as_ref().filter(|_| allowed).zip(self.clients.upgrade())
        else {
            self.tracking = false;
            self.menu.close();
            return;
        };
        let interactive = matches!(event, Leader(_));
        let moving = matches!(event, Cursor(..));
        let (mut phase, prefix, mut next_keys, mut remaining_ms) = match event {
            Started(remaining) | Leader(remaining) => {
                self.menu.start(interactive);
                self.sequence_id += 1;
                clients.latest.store(self.sequence_id, Ordering::Relaxed);
                (
                    SeqPhase::Started,
                    &[][..],
                    self.next_keys(sequences, &[], &[]),
                    remaining,
                )
            }
            _ if !self.tracking => return,
            Advanced(keys, overlap, remaining) => (
                SeqPhase::Advanced,
                keys,
                self.next_keys(sequences, keys, overlap),
                remaining,
            ),
            Cursor(keys, remaining) => (
                SeqPhase::Advanced,
                keys,
                self.menu.displayed_keys(),
                remaining,
            ),
            Completed(keys) => (SeqPhase::Completed, keys, Arc::default(), 0),
            Cancelled(keys) => (SeqPhase::Cancelled, keys, Arc::default(), 0),
            TimedOut(keys) => (SeqPhase::TimedOut, keys, Arc::default(), 0),
        };
        let menu = if moving {
            self.menu.cursor()
        } else {
            self.menu.snapshot(
                sequences,
                &mut phase,
                prefix,
                &mut next_keys,
                &mut remaining_ms,
            )
        };
        self.tracking = matches!(phase, SeqPhase::Started | SeqPhase::Advanced);
        if let Err(error) = tx.try_send(ServerMessage::SeqState {
            sequence_id: self.sequence_id,
            remaining_ms,
            phase,
            menu,
            prefix: render_sequence(prefix),
            next_keys,
        }) {
            // Never follow a dropped start with an orphaned tail.
            self.menu.close();
            if phase == SeqPhase::Started {
                self.tracking = false;
            }
            log::error!("could not send SeqState event: {error}");
        }
    }

    fn next_keys(
        &mut self,
        sequences: &KeySeqsToFKeys,
        keys: &[u16],
        overlap: &[u16],
    ) -> Arc<[String]> {
        // An overlap-only match can leave a tentative end marker on the
        // standard path. The open path already includes that branch.
        let single = keys == overlap || keys.strip_suffix(&[KEY_OVERLAP_MARKER]) == Some(overlap);
        if single && let Some(hit) = self.hints.get(overlap) {
            return Arc::clone(hit);
        }
        let mut names = Vec::new();
        let mut path = Vec::with_capacity(overlap.len() + 1);
        path.extend_from_slice(overlap);
        self.collect_next(sequences, &mut path, &mut names);
        if !single {
            path.clear();
            path.extend_from_slice(keys);
            self.collect_next(sequences, &mut path, &mut names);
        }
        names.sort_unstable();
        names.dedup();
        let names: Arc<[String]> = names.into();
        // Never cache a union under just one of its two prefixes.
        let cost = overlap.len() + names.len();
        if single && !names.is_empty() && self.cached_elements + cost <= CACHE_BUDGET {
            self.hints.insert(overlap.to_vec(), Arc::clone(&names));
            self.cached_elements += cost;
        }
        names
    }

    // PatriciaMap supports prefix probes but has no immediate-child iterator.
    // Probe just the configured elements and stop at the first visible key.
    // Only a chord opener or an overlap end marker can be transparent.
    fn collect_next(
        &self,
        sequences: &KeySeqsToFKeys,
        path: &mut Vec<u16>,
        names: &mut Vec<String>,
    ) {
        for &key in &self.keys {
            path.push(key);
            if sequences.descendant_exists(&*path) {
                if key == KEY_OVERLAP_MARKER || is_chord_opener(key) {
                    self.collect_next(sequences, path, names);
                } else {
                    names.push(render_sequence(&[key]));
                }
            }
            path.pop();
        }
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
    fn permission_sender_and_subscription_are_all_required() {
        let keys = [u16::from(OsCode::KEY_G)];
        let mut sequences = KeySeqsToFKeys::new();
        sequences.insert(keys, (0, 0));
        let mut notifications = SeqNotifications::new(Box::new(keys));
        let (sender, rx) = sync_channel(4);
        let tx = Some(sender);
        notifications.send(&tx, true, &sequences, SeqEvent::Started(500));
        let _client = notifications.subscribe();
        notifications.send(&None, true, &sequences, SeqEvent::Started(500));
        notifications.send(&tx, false, &sequences, SeqEvent::Started(500));
        assert!(rx.try_recv().is_err());
        assert!(notifications.hints.is_empty());
        notifications.send(&tx, true, &sequences, SeqEvent::Started(500));
        let ServerMessage::SeqState { next_keys, .. } = rx.try_recv().unwrap() else {
            panic!("expected a sequence notification")
        };
        assert_eq!(&*next_keys, ["g"]);
        assert!(Arc::ptr_eq(
            &next_keys,
            &notifications.next_keys(&sequences, &[], &[])
        ));

        notifications.reload(Box::default());
        assert!(notifications.hints.is_empty());
        assert_eq!(notifications.cached_elements, 0);
        notifications.send(&tx, true, &sequences, SeqEvent::TimedOut(&[]));
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn queued_updates_cannot_cross_subscription_or_reload_boundaries() {
        let mut notifications = SeqNotifications::default();
        let sequences = KeySeqsToFKeys::new();
        let (sender, rx) = sync_channel(8);
        let tx = Some(sender);
        let read_id = || {
            let ServerMessage::SeqState { sequence_id, .. } = rx.try_recv().unwrap() else {
                panic!("expected sequence progress")
            };
            sequence_id
        };
        let first = notifications.subscribe().join();
        notifications.send(&tx, true, &sequences, SeqEvent::Started(500));
        let late = notifications.subscribe().join();
        notifications.send(&tx, true, &sequences, SeqEvent::Completed(&[]));
        let old = read_id();
        assert_eq!(old, read_id());
        assert!(first.accepts(old));
        assert!(!late.accepts(old));
        drop((first, late));

        let fresh = notifications.subscribe().join();
        assert!(!fresh.accepts(old));
        notifications.send(&tx, true, &sequences, SeqEvent::Started(500));
        let current = read_id();
        assert!(fresh.accepts(current));
        notifications.reload(Box::default());
        assert!(!fresh.accepts(current));
        notifications.send(&tx, true, &sequences, SeqEvent::Started(500));
        assert!(fresh.accepts(read_id()));
    }

    #[test]
    fn cache_limit_never_truncates_next_keys() {
        let mut trie = KeySeqsToFKeys::new();
        let g = u16::from(OsCode::KEY_G);
        let r = u16::from(OsCode::KEY_R);
        let mut notifications = SeqNotifications::new(Box::new([g, r]));
        for n in 1..=33 {
            trie.insert([vec![g; n], vec![r]].concat(), (0, 0));
        }
        for n in 1..=32 {
            let prefix = vec![g; n];
            assert_eq!(
                &*notifications.next_keys(&trie, &prefix, &prefix),
                ["g", "r"]
            );
        }
        assert!(notifications.cached_elements <= CACHE_BUDGET);
        assert!(notifications.hints.len() < 32);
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
        notifications.send(&tx, true, &sequences, SeqEvent::Started(500));
        assert!(matches!(
            rx.try_recv(),
            Ok(ServerMessage::LayerChange { .. })
        ));
        notifications.send(&tx, true, &sequences, SeqEvent::Cancelled(&[]));
        assert!(rx.try_recv().is_err());
        assert!(notifications.hints.is_empty());
        notifications.send(&tx, true, &sequences, SeqEvent::Started(500));
        assert!(matches!(
            rx.try_recv(),
            Ok(ServerMessage::SeqState {
                phase: SeqPhase::Started,
                menu: None,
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
        let _guard = crate::tests::cfg_parse_guard();
        let cfg = "(defcfg danger-tcp-allow-keylogging yes) (defsrc a) (deflayer base a)";
        let k = Mutex::new(crate::Kanata::new_from_str(cfg, Default::default()).unwrap());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let _client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (writer, peer) = listener.accept().unwrap();
        let addr = peer.to_string();
        let clients = Connections::default();
        clients.lock().insert(
            addr.clone(),
            Connection::new(crate::tcp_server::ClientStream::Tcp(writer)),
        );
        let count = || k.lock().seq_notifications.clients.strong_count();
        let enabled = || {
            clients.lock()[&addr].is_subscribed_to(&ServerMessage::SeqState {
                sequence_id: 1,
                remaining_ms: 500,
                prefix: String::new(),
                phase: SeqPhase::Started,
                menu: None,
                next_keys: Arc::default(),
            })
        };
        let replace =
            |options: &[String]| Connection::set_subscriptions(&clients, &addr, &k, options, false);
        let immediate = || match &clients.lock()[&addr].stream {
            crate::tcp_server::ClientStream::Tcp(s) => s.nodelay().unwrap(),
            #[cfg(unix)]
            _ => unreachable!(),
        };
        assert_eq!(count(), 0);
        assert!(!immediate());
        assert!(replace(&[SEQ_STATE.into(), "invalid".into()]).is_err());
        assert_eq!(count(), 0);
        replace(&[SEQ_STATE.into(), SEQ_STATE.into()]).unwrap();
        let browse = [SEQ_STATE.into(), "SeqBrowse".into()];
        // Config permission alone never grants interactive input, nor can
        // a TCP client request it when the host has enabled private events.
        let session =
            |options: &[String]| Connection::set_subscriptions(&clients, &addr, &k, options, true);
        assert!(session(&browse).is_err());
        k.lock().set_host_allows_keylogging(true);
        assert!(replace(&browse).is_err());
        assert!(session(&browse[1..]).is_err());
        assert!(!k.lock().seq_notifications.menu.subscribed());
        session(&browse).unwrap();
        assert!(k.lock().seq_notifications.menu.subscribed());
        replace(&[SEQ_STATE.into()]).unwrap();
        assert!(!k.lock().seq_notifications.menu.subscribed());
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
