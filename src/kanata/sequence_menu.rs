//! Optional keyboard navigation for the authenticated session host. The cursor
//! indexes the same next-key list we send. The client cannot inject a choice,
//! request an action, or make the matcher wait for the presentation.
use super::*;
use kanata_keyberon::action::Action;
use kanata_parser::trie::GetOrDescendentExistsResult::{HasValue, InTrie};
use kanata_tcp_protocol::{SeqMenu, SeqPhase};
use std::collections::HashMap;
use std::sync::Weak;

// Give deliberate browsing room, without trapping input indefinitely if the
// user walks away. Ordinary typing keeps the configured matcher timeout.
const BROWSE_IDLE: u16 = 30_000;

struct Destination {
    layer: usize,
    name: String,
    timeout: u16,
    names: Arc<[String]>,
    codes: Vec<u16>,
}

#[derive(Default)]
pub(crate) struct SequenceMenu {
    client: Weak<()>,
    // Built only for the session subscriber, never on the physical input path.
    keys: HashMap<String, u16>,
    targets: HashMap<(u8, u16), Destination>,
    active: bool,
    target: Option<(u8, u16)>,
    selected: Option<usize>,
    restore: Option<u16>,
    names: Arc<[String]>,
    choices: Vec<Option<u16>>,
    branches: Vec<usize>,
    depth: usize,
    // If the subscriber disappears, give the current input its normal
    // deadline back. Keep this across close() until the next layout tick.
    extended: Option<BrowseTimeout>,
    // Keep ownership until key-up even across completion, reload or disconnect.
    held: Vec<OsCode>,
}

enum BrowseTimeout {
    Sequence,
    Layer { coord: (u8, u16), timeout: u16 },
}

impl SequenceMenu {
    pub(super) fn needs_filter(&self) -> bool {
        self.active || !self.held.is_empty() || self.extended.is_some()
    }

    pub(super) fn restore_timeout_if_detached(
        &mut self,
        layout: &mut BorrowedKLayout<'_>,
        state: &mut SequenceState,
    ) {
        if self.extended.is_none() || (self.active && self.subscribed()) {
            return;
        }
        match self.extended.take() {
            Some(BrowseTimeout::Sequence) if state.is_active() => {
                state.ticks_until_timeout = state.ticks_until_timeout.min(state.sequence_timeout);
            }
            Some(BrowseTimeout::Layer { coord, timeout })
                if layout.oneshot.keys.contains(&coord) =>
            {
                layout.oneshot.timeout = layout.oneshot.timeout.min(timeout);
            }
            _ => {}
        }
    }

    pub(crate) fn subscribed(&self) -> bool {
        self.client.strong_count() > 0
    }

    pub(crate) fn owns(&self, key: OsCode) -> bool {
        self.held.contains(&key)
    }

    pub(super) fn expires(&self, layout: &BorrowedKLayout<'_>) -> bool {
        let shot = &layout.oneshot;
        self.target.is_some_and(|coord| shot.keys.contains(&coord))
            && shot.timeout == 1
            && !shot.release_on_next_tick
            && shot.pause_input_processing_ticks == 0
    }

    pub(super) fn revoke(&mut self) {
        self.client = Weak::new();
        self.close();
    }

    pub(crate) fn close(&mut self) {
        self.active = false;
        self.target = None;
        self.selected = None;
        self.restore = None;
        if !self.names.is_empty() {
            self.names = Arc::default();
        }
        self.choices.clear();
        self.branches.clear();
        self.depth = 0;
    }

    pub(crate) fn start(&mut self, eligible: bool) {
        self.close();
        self.active = eligible && self.subscribed();
    }

    pub(crate) fn snapshot(
        &mut self,
        sequences: &KeySeqsToFKeys,
        phase: &mut SeqPhase,
        prefix: &[u16],
        names: &mut Arc<[String]>,
        remaining: &mut u16,
    ) -> Option<SeqMenu> {
        if !self.active {
            return None;
        }
        if !self.subscribed() || prefix.iter().any(|k| k & !MASK_KEYCODES != 0) {
            // Modified and overlapping chords keep their real press/release
            // semantics. Never synthesize an unmodified version of a chord.
            self.close();
            return None;
        }
        if *phase == SeqPhase::Completed
            && self.target.is_none()
            && let HasValue(coord) = sequences.get_or_descendant_exists(prefix)
            && let Some(dest) = self.targets.get(&coord)
        {
            // A generated path still needs one more key. The real one-shot
            // continues to own its timing and consumes a normal press as usual.
            self.target = Some(coord);
            *phase = SeqPhase::Advanced;
            *remaining = dest.timeout;
        }
        if !matches!(phase, SeqPhase::Started | SeqPhase::Advanced) {
            self.close();
            return None;
        }
        self.choices.clear();
        self.branches.clear();
        if let Some(dest) = self.target.and_then(|c| self.targets.get(&c)) {
            names.clone_from(&dest.names);
            self.choices.extend(dest.codes.iter().copied().map(Some));
        } else {
            let mut path = prefix.to_vec();
            for (i, name) in names.iter().enumerate() {
                let choice = self.keys.get(name).copied().filter(|key| {
                    path.push(*key);
                    let result = sequences.get_or_descendant_exists(&path);
                    path.pop();
                    if result == InTrie
                        || matches!(result, HasValue(c) if self.targets.contains_key(&c))
                    {
                        self.branches.push(i);
                    }
                    matches!(result, InTrie | HasValue(_))
                });
                self.choices.push(choice);
            }
        }
        self.names.clone_from(names);
        if let Some(previous) = self.restore.take() {
            self.selected = self.choices.iter().position(|c| *c == Some(previous));
        } else if self.selected.is_some_and(|i| {
            self.depth != prefix.len() || self.choices.get(i).is_none_or(Option::is_none)
        }) {
            self.selected = self.choices.iter().position(Option::is_some);
        }
        self.depth = prefix.len();
        self.cursor()
    }

    pub(crate) fn displayed_keys(&self) -> Arc<[String]> {
        self.names.clone()
    }

    pub(crate) fn cursor(&self) -> Option<SeqMenu> {
        self.active.then(|| SeqMenu {
            selected: self.selected,
            branches: self.branches.clone(),
            layer: self.target.map(|coord| self.targets[&coord].name.clone()),
        })
    }

    fn move_by(&mut self, delta: isize) {
        let count = self.choices.len() as isize;
        let start = self
            .selected
            .map_or(if delta > 0 { -1 } else { 0 }, |i| i as isize);
        for step in 1..=count {
            let i = (start + step * delta).rem_euclid(count) as usize;
            if self.choices[i].is_some() {
                self.selected = Some(i);
                break;
            }
        }
    }
}

impl Kanata {
    pub(crate) fn subscribe_sequence_menu(&mut self) -> Arc<()> {
        if let Some(token) = self.seq_notifications.menu.client.upgrade() {
            return token;
        }
        self.configure_sequence_menu();
        let token = Arc::new(());
        self.seq_notifications.menu.client = Arc::downgrade(&token);
        token
    }

    pub(crate) fn configure_sequence_menu(&mut self) {
        let layout = self.layout.b();
        let menu = &mut self.seq_notifications.menu;
        menu.close();
        menu.keys = self
            .seq_notifications
            .keys
            .iter()
            .copied()
            .filter(|k| k & !MASK_KEYCODES == 0)
            .map(|k| (OsCode::from(k).to_string().to_lowercase(), k))
            .collect();
        menu.targets.clear();
        for (id, &index) in &self.virtual_keys {
            if !id.starts_with("kp-seq-") {
                continue;
            }
            let Action::OneShot(shot) = layout.layers[0][FAKE_KEY_ROW as usize][index] else {
                continue;
            };
            let Action::Layer(layer) = *shot.action else {
                continue;
            };
            let name = &self.layer_info[layer].name;
            if name == "launcher" {
                continue;
            }
            let mut rows: Vec<_> = layout.layers[layer][0]
                .iter()
                .enumerate()
                .filter_map(|(code, action)| {
                    let key = OsCode::from_u16(code as u16)?;
                    match action {
                        Action::NoOp
                        | Action::Trans
                        | Action::Layer(_)
                        | Action::DefaultLayer(_) => None,
                        Action::KeyCode(k) if OsCode::from(*k) == key => None,
                        _ => Some((key.to_string().to_lowercase(), code as u16)),
                    }
                })
                .collect();
            if rows.is_empty() {
                continue;
            }
            rows.sort_unstable();
            let (names, codes): (Vec<_>, Vec<_>) = rows.into_iter().unzip();
            menu.targets.insert(
                (FAKE_KEY_ROW, index as u16),
                Destination {
                    layer,
                    name: name.clone(),
                    timeout: shot.timeout,
                    names: names.into(),
                    codes,
                },
            );
        }
    }

    pub(super) fn finish_sequence_layer(
        &mut self,
        layer: usize,
        tx: &Option<Sender<ServerMessage>>,
    ) {
        let menu = &self.seq_notifications.menu;
        if let Some(target) = menu.target.and_then(|c| menu.targets.get(&c))
            && layer != target.layer
        {
            self.seq_notifications.send(
                tx,
                self.allows_keylogging(),
                &self.sequences,
                SeqEvent::Completed(&self.sequence_state.sequence),
            );
        }
    }
}

impl SeqNotifications {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn handle_menu_event(
        &mut self,
        event: Event,
        layout: &mut BorrowedKLayout<'_>,
        state: &mut SequenceState,
        sequences: &KeySeqsToFKeys,
        backtrack: bool,
        kbd_out: &mut KbdOut,
        tx: &Option<Sender<ServerMessage>>,
        allowed: bool,
    ) -> Result<bool> {
        use OsCode::*;
        let (row, code) = event.coord();
        if row != NORMAL_KEY_ROW {
            return Ok(false);
        }
        let Some(key) = OsCode::from_u16(code) else {
            return Ok(false);
        };
        if !matches!(
            key,
            KEY_UP | KEY_DOWN | KEY_RIGHT | KEY_LEFT | KEY_ESC | KEY_ENTER
        ) {
            return Ok(false);
        }
        let menu = &mut self.menu;
        if let Some(index) = menu.held.iter().position(|&k| k == key) {
            if matches!(event, Event::Release(..)) {
                menu.held.swap_remove(index);
            } else if matches!(key, KEY_UP | KEY_DOWN)
                && menu.active
                && menu.subscribed()
                && allowed
            {
                menu.move_by(if key == KEY_UP { -1 } else { 1 });
                let remaining = if menu.target.is_some() {
                    layout.oneshot.timeout
                } else {
                    state.ticks_until_timeout
                };
                self.send(
                    tx,
                    allowed,
                    sequences,
                    SeqEvent::Cursor(&state.sequence, remaining),
                );
            }
            return Ok(true);
        }
        if !matches!(event, Event::Press(..)) || !menu.active || !menu.subscribed() || !allowed {
            return Ok(false);
        }
        let coord = menu.target;
        let in_layer = coord.is_some();
        let layer = layout.current_layer();
        let in_context = if let Some(coord) = coord {
            menu.targets[&coord].layer == layer
                && layout.oneshot.keys.len() == 1
                && layout.oneshot.keys.contains(&coord)
                && !layout.oneshot.release_on_next_tick
        } else {
            layer == 0 && state.is_active()
        };
        // Existing bindings take priority. Never change an ordinary layer, a
        // modified input, or the handling of keys in an authored sequence.
        let action = layout.layers[layer][0][code as usize];
        let action = if matches!(action, Action::Trans) {
            layout.layers[0][0][code as usize]
        } else {
            action
        };
        let free = match action {
            Action::Trans | Action::NoOp => true,
            Action::KeyCode(k) => OsCode::from(k) == key,
            _ => false,
        };
        if !in_context
            || !free
            || layout.keycodes().any(|k| k.is_mod())
            || menu.choices.contains(&Some(code))
            || (!in_layer && menu.names.contains(&key.to_string().to_lowercase()))
            || (key != KEY_ESC && !menu.choices.iter().any(Option::is_some))
        {
            return Ok(false);
        }
        menu.held.push(key);

        let remaining = BROWSE_IDLE;
        match key {
            KEY_ESC => {
                if in_layer {
                    layout.oneshot.release_on_next_tick = true;
                } else {
                    cancel_sequence(state, kbd_out)?;
                }
                self.send(tx, allowed, sequences, SeqEvent::Cancelled(&state.sequence));
                return Ok(true);
            }
            KEY_UP | KEY_DOWN => menu.move_by(if key == KEY_UP { -1 } else { 1 }),
            KEY_LEFT => {
                if let Some(last) = state.sequence.pop() {
                    if in_layer {
                        layout.oneshot.release_on_next_tick = true;
                        menu.target = None;
                        state.activity = SequenceActivity::Active;
                    }
                    menu.restore = Some(last);
                    state.raw_oscs.pop();
                    state.overlapped_sequence.clone_from(&state.sequence);
                } else if menu.selected.is_none() {
                    menu.move_by(1);
                }
            }
            KEY_ENTER | KEY_RIGHT => {
                let had_selection = menu.selected.is_some();
                if !had_selection {
                    menu.move_by(1);
                }
                if let Some(index) = menu.selected
                    && (menu.branches.contains(&index) || (key == KEY_ENTER && had_selection))
                    && let Some(choice) = menu.choices[index]
                {
                    if in_layer {
                        // Resolve the actual mapped action, including host messages,
                        // by taking exactly the same layout path as a physical tap.
                        layout.event_to_front(Event::Release(0, choice));
                        layout.event_to_front(Event::Press(0, choice));
                        return Ok(true);
                    }
                    let matched = do_sequence_press_logic(
                        state,
                        &KeyCode::from(OsCode::from(choice)),
                        0,
                        kbd_out,
                        sequences,
                        backtrack,
                        layout,
                    )?;
                    if let Some(keys) = matched {
                        self.send(tx, allowed, sequences, SeqEvent::Completed(keys));
                        return Ok(true);
                    }
                    if !state.is_active() {
                        self.send(tx, allowed, sequences, SeqEvent::Cancelled(&state.sequence));
                        return Ok(true);
                    }
                }
            }
            _ => unreachable!(),
        }
        if let Some(coord) = menu.target {
            menu.extended = Some(BrowseTimeout::Layer {
                coord,
                timeout: menu.targets[&coord].timeout,
            });
            layout.oneshot.timeout = remaining;
        } else {
            menu.extended = Some(BrowseTimeout::Sequence);
            state.ticks_until_timeout = remaining;
        }
        let update = if menu.depth == state.sequence.len() {
            SeqEvent::Cursor(&state.sequence, remaining)
        } else {
            SeqEvent::Advanced(&state.sequence, &state.overlapped_sequence, remaining)
        };
        self.send(tx, allowed, sequences, update);
        Ok(true)
    }
}
