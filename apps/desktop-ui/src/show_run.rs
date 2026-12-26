//! The running show: one cue engine and one lighting state for the whole
//! window. It belongs to the window and not to a page, so a show keeps running
//! while another page is open. The Cues page edits the list and the live view
//! operates it, both on this same runner.

use crate::cue_ui::{apply_fired, dashboard_rows, engine_cues, patch};
use cablepath_app_dto::{CueListDto, ItemOutcomeDto};
use cablepath_showctl::live::{LiveView, nearest, view};
use cablepath_showctl::{Engine, Fired, Fixture, Lights};
use leptos::prelude::*;

/// The computer's clock: the running count in ms, and the local time of day.
/// Read in the desktop app only; elsewhere there is no show to time.
pub fn clock() -> Option<(i64, i64)> {
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    {
        let d = js_sys::Date::new_0();
        let day = ((i64::from(d.get_hours()) * 60 + i64::from(d.get_minutes())) * 60
            + i64::from(d.get_seconds()))
            * 1000
            + i64::from(d.get_milliseconds());
        Some((d.get_time() as i64, day))
    }
    #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
    {
        None
    }
}

/// One universe on the levels panel: label, slot values, fading.
pub type Universe = (String, Vec<u8>, bool);

#[derive(Default)]
struct Show {
    engine: Engine,
    lights: Lights,
    patch: Vec<Fixture>,
    /// Which project the list came from, and the list itself.
    project: String,
    list: CueListDto,
    /// The planned start, held from the first GO so that midnight does not move it.
    planned: Option<i64>,
    last: Option<i64>,
    /// The time of day at the last tick, to see which clock triggers passed.
    last_day: Option<i64>,
    /// (cue id, time of day) of every clock trigger of the list.
    clocks: Vec<(u32, i64)>,
    /// (key chord text, cue id) of every hotkey trigger of the list.
    keys: Vec<(String, u32)>,
}

/// The clock and hotkey triggers of a list. A trigger that cannot be read is
/// left out (the Cues page reports it).
fn index_triggers(list: &CueListDto) -> (Vec<(u32, i64)>, Vec<(String, u32)>) {
    use cablepath_showctl::trigger::{Trigger, parse_list};
    let (mut clocks, mut keys) = (Vec::new(), Vec::new());
    for c in &list.cues {
        let (Ok(id), Ok(ts)) = (u32::try_from(c.id), parse_list(&c.triggers)) else {
            continue;
        };
        for t in ts {
            match t {
                Trigger::Clock { at_ms } => clocks.push((id, at_ms)),
                Trigger::Hotkey { key } => keys.push((key, id)),
            }
        }
    }
    (clocks, keys)
}

impl Show {
    fn started(&self) -> bool {
        !self.engine.played().is_empty()
    }
}

#[derive(Clone, Copy)]
pub struct ShowRunner {
    show: StoredValue<Show>,
    pub live: RwSignal<LiveView>,
    pub levels: RwSignal<Vec<Universe>>,
    /// Local time of day, in ms; `None` without a clock.
    pub now: RwSignal<Option<i64>>,
    /// What to take from a time to get its local time of day.
    midnight: RwSignal<i64>,
    /// Outputs to the network are off at every start and for every project.
    pub net_on: RwSignal<bool>,
    pub osc_on: RwSignal<bool>,
    pub auto_next: RwSignal<bool>,
    /// The first cue starts by itself at the planned time.
    pub timed_start: RwSignal<bool>,
    /// What the network refused, and why the last light cue was refused.
    pub net_error: RwSignal<Option<String>>,
    pub refused: RwSignal<Option<String>>,
    /// The last answer of the media servers to a server cue (cue id, one
    /// outcome per action). The desk takes renames and moves from it.
    pub server_result: RwSignal<Option<(i64, Vec<ItemOutcomeDto>)>>,
    /// What the servers refused or could not find, in words, for the desk.
    pub server_notes: RwSignal<Vec<String>>,
    /// The four emergency macros: the cue each one starts.
    pub macros: RwSignal<[Option<i64>; 4]>,
    /// Ids of the media servers switched on. Empty at every start.
    pub servers_on: RwSignal<Vec<String>>,
}

impl Default for ShowRunner {
    fn default() -> Self {
        Self::new()
    }
}

fn put<T: PartialEq + Send + Sync + 'static>(s: RwSignal<T>, v: T) {
    if s.with_untracked(|old| *old != v) {
        s.set(v);
    }
}

impl ShowRunner {
    pub fn new() -> Self {
        Self {
            show: StoredValue::new(Show::default()),
            live: RwSignal::new(LiveView::default()),
            levels: RwSignal::new(Vec::new()),
            now: RwSignal::new(clock().map(|c| c.1)),
            midnight: RwSignal::new(0),
            net_on: RwSignal::new(false),
            osc_on: RwSignal::new(false),
            auto_next: RwSignal::new(false),
            timed_start: RwSignal::new(false),
            net_error: RwSignal::new(None),
            refused: RwSignal::new(None),
            server_result: RwSignal::new(None),
            server_notes: RwSignal::new(Vec::new()),
            macros: RwSignal::new([None; 4]),
            servers_on: RwSignal::new(Vec::new()),
        }
    }

    /// Start the clock. Called once, by the window.
    /// The runner of this window. It lives outside the page tree: changing the
    /// language rebuilds every page, and a running show must not stop for that.
    pub fn of_window() -> Self {
        thread_local! {
            static RUNNER: (Owner, ShowRunner) = {
                let owner = Owner::new_root(None);
                let runner = owner.with(ShowRunner::new);
                runner.start();
                (owner, runner)
            };
        }
        RUNNER.with(|r| r.1)
    }

    pub fn start(self) {
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        set_interval(move || self.step(), std::time::Duration::from_millis(100));
    }

    /// Take the saved list. The same project keeps its show running; another
    /// project starts from nothing, with its outputs off.
    pub fn load(self, project: &str, list: &CueListDto) {
        // A list that cannot be read is reported on the Cues page; the engine
        // keeps the last good one.
        let Ok(cues) = engine_cues(list) else { return };
        let other = self
            .show
            .with_value(|s| s.project != project && (s.list.cues != list.cues || !s.started()));
        // An edit of a media cue that is playing reaches the player at once.
        #[allow(unused_variables)]
        let live = if other {
            Vec::new()
        } else {
            let now = clock().map_or(0, |c| c.0);
            self.show.with_value(|s| {
                let running: Vec<u32> = s.engine.running(now).iter().map(|r| r.cue_id).collect();
                crate::cue_ui::live_edits(&s.list, list, &running)
            })
        };
        if other {
            self.net_on.set(false);
            self.osc_on.set(false);
            self.auto_next.set(false);
            self.timed_start.set(false);
            self.net_error.set(None);
            self.refused.set(None);
            self.server_result.set(None);
            self.server_notes.set(Vec::new());
            self.macros.set([None; 4]);
            // Switching a project off must not leave its servers listening.
            for id in self.servers_on.get_untracked() {
                self.set_server_on(&id, false);
            }
        }
        self.show.update_value(|s| {
            if other {
                *s = Show {
                    engine: Engine::new(cues),
                    ..Show::default()
                };
            } else if s.list.cues != list.cues {
                s.engine.replace_cues(cues);
            }
            s.project = project.into();
            s.patch = patch(list);
            s.list = list.clone();
            (s.clocks, s.keys) = index_triggers(list);
        });
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        for (id, m) in &live {
            let _ = crate::api::media_send(&crate::cue_ui::media_update_message(*id, m));
        }
        self.refresh();
    }

    /// The time of day of a moment the live view shows.
    pub fn time_of_day(self, ms: i64) -> i64 {
        ms - self.midnight.get()
    }

    fn refresh(self) {
        // Without a clock the list still shows, with no time in it.
        let (now, day) = clock().unzip();
        put(self.now, day);
        if let (Some(n), Some(d)) = (now, day) {
            put(self.midnight, n - d);
        }
        let (live, levels) = self
            .show
            .try_update_value(|s| {
                if !s.started() {
                    s.planned = match (now, day, s.list.start_ms) {
                        (Some(n), Some(d), Some(t)) => Some(nearest(n, d, t)),
                        _ => None,
                    };
                }
                (
                    view(&s.engine, s.planned, now.unwrap_or(0)),
                    dashboard_rows(&s.lights),
                )
            })
            .unwrap_or_default();
        put(self.live, live);
        put(self.levels, levels);
    }

    fn fired(self, fired: &[Fired]) {
        let mut refused = None;
        self.show.update_value(|s| {
            // What the engine could not do by itself is said the same way.
            refused = s.engine.take_notices().pop();
            for f in fired {
                if let Err(e) = apply_fired(&mut s.lights, f, &s.patch) {
                    refused = Some(e);
                }
            }
        });
        if refused.is_some() {
            self.refused.set(refused);
        }
        if self.osc_on.get_untracked() {
            crate::cue_ui::send_osc(fired, self.net_error);
        }
        self.run_servers(fired);
        self.run_media(fired);
        self.run_control(fired);
    }

    /// Hand the media cues that just started to the media player, which plays
    /// them like cues of its own list. Says so when the player is not running.
    #[allow(unused_variables)]
    fn run_media(self, fired: &[Fired]) {
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        for f in fired {
            let cablepath_showctl::CueKind::Media { media } = &f.kind else {
                continue;
            };
            let msg = crate::cue_ui::media_message(f.cue_id, media);
            match crate::api::media_send(&msg) {
                Ok(true) => {}
                Ok(false) => self.net_error.set(Some(
                    crate::i18n::tr("Le lecteur m\u{e9}dia n\u{2019}est pas d\u{e9}marr\u{e9} : ouvrez la page Serveur m\u{e9}dia une fois.").into(),
                )),
                Err(e) => self.net_error.set(Some(e)),
            }
        }
    }

    /// Start, stop, pause or resume the media cue a control cue names by number.
    #[allow(unused_variables)]
    fn run_control(self, fired: &[Fired]) {
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        for f in fired {
            let cablepath_showctl::CueKind::Control { control } = &f.kind else {
                continue;
            };
            let list = self.show.with_value(|s| s.list.clone());
            let msgs = crate::cue_ui::control_messages(&list, control);
            if msgs.is_empty() {
                self.refused.set(Some(format!(
                    "{} {}",
                    crate::i18n::tr("Cue de contr\u{f4}le : aucune cue m\u{e9}dia num\u{e9}rot\u{e9}e"),
                    control.target
                )));
                continue;
            }
            for msg in msgs {
                match crate::api::media_send(&msg) {
                    Ok(true) => {}
                    Ok(false) => self.net_error.set(Some(
                        crate::i18n::tr("Le lecteur m\u{e9}dia n\u{2019}est pas d\u{e9}marr\u{e9} : ouvrez la page Serveur m\u{e9}dia une fois.").into(),
                    )),
                    Err(e) => self.net_error.set(Some(e)),
                }
            }
        }
    }

    /// Stop everything the media player runs for this list.
    fn stop_media(self) {
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        let _ = crate::api::media_send(&serde_json::json!({ "op": "stopAll" }));
    }

    /// Hand the server cues that just started to the desktop shell. A server
    /// that is switched off answers `off` and nothing is sent to it.
    #[allow(unused_variables)]
    fn run_servers(self, fired: &[Fired]) {
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        for f in fired {
            let cablepath_showctl::CueKind::Server { items } = &f.kind else {
                continue;
            };
            let servers = self.show.with_value(|s| s.list.servers.clone());
            let (id, items) = (f.cue_id, items.clone());
            leptos::task::spawn_local(async move {
                match crate::api::server_run(&servers, &items).await {
                    Ok(out) => self.server_done(id, &servers, out),
                    Err(e) => self.net_error.set(Some(e)),
                }
            });
        }
    }

    /// What the servers answered: Art-Net triggers go into the lighting state
    /// (the one sender), the rest is kept for the desk.
    #[allow(dead_code)]
    fn server_done(
        self,
        cue_id: u32,
        servers: &[cablepath_app_dto::ServerDto],
        out: Vec<ItemOutcomeDto>,
    ) {
        let now = clock().map_or(0, |c| c.0);
        let orders = crate::server_ui::dmx_levels(servers, &out);
        let label = self.show.with_value(|s| {
            s.list
                .cues
                .iter()
                .find(|c| c.id == i64::from(cue_id))
                .map_or_else(|| cue_id.to_string(), |c| c.number.clone())
        });
        self.show.update_value(|s| {
            for (spec, levels) in &orders {
                s.lights.apply(spec, levels, 0, now, false);
            }
        });
        let notes = crate::server_ui::outcome_notes(&label, &out);
        self.server_notes.update(|n| {
            n.retain(|t| !t.starts_with(&format!("{label}\u{a0}:")));
            n.extend(notes);
        });
        self.server_result.set(Some((i64::from(cue_id), out)));
    }

    /// Switch one media server on or off. The shell sends nothing to a server
    /// that is off; the switch only shows on when the shell has agreed.
    #[allow(unused_variables)]
    pub fn set_server_on(self, id: &str, on: bool) {
        if !on {
            self.servers_on.update(|v| v.retain(|s| s != id));
        }
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        {
            let id = id.to_string();
            leptos::task::spawn_local(async move {
                match crate::api::server_set_on(&id, on).await {
                    Ok(()) if on => self.servers_on.update(|v| {
                        if !v.contains(&id) {
                            v.push(id);
                        }
                    }),
                    Ok(()) => {}
                    Err(e) => self.net_error.set(Some(e)),
                }
            });
        }
    }

    /// BACK: the last cue played becomes NEXT again and the state before it
    /// comes back. It does not replay the cue; GO does.
    pub fn back(self) {
        // The engine stops everything running when it steps back; the media player must stop with it.
        self.stop_media();
        self.act(|e, now| e.back(now));
    }

    /// GO TO: make the cue with this number NEXT and restore the state as if
    /// the cues before it had played. Nothing starts. Says why when no cue has
    /// that number.
    pub fn go_to(self, number: &str) -> Result<(), String> {
        let id = self
            .show
            .with_value(|s| s.engine.find_number(number))
            .ok_or_else(|| {
                format!(
                    "{} {}",
                    crate::i18n::tr("Aucune cue num\u{e9}ro"),
                    number.trim()
                )
            })?;
        self.refused.set(None);
        // The engine stops everything running when it jumps; the media player must stop with it, or the
        // desk says nothing is playing while picture and sound go on.
        self.stop_media();
        self.act(|e, now| e.jump(id, now));
        Ok(())
    }

    /// Start the cue of emergency macro `n` (1 to 4) now.
    pub fn fire_macro(self, n: usize) {
        self.act(|e, now| e.fire_macro(n, now));
    }

    /// Put a cue on macro `n` (1 to 4), or take it off.
    pub fn set_macro(self, n: usize, cue_id: Option<i64>) {
        let id = cue_id.and_then(|c| u32::try_from(c).ok());
        let mut ok = false;
        self.show.update_value(|s| ok = s.engine.set_macro(n, id));
        if ok {
            self.macros.update(|m| m[n - 1] = cue_id);
        }
    }

    /// Everything that is due by now: chained cues, the timed start, fades.
    pub fn step(self) {
        let Some((now, day)) = clock() else { return };
        let timed = self.timed_start.get_untracked();
        let (fired, began) = self
            .show
            .try_update_value(|s| {
                let due = timed
                    && !s.started()
                    && s.planned
                        .is_some_and(|p| s.last.is_some_and(|l| l < p) && p <= now);
                s.last = Some(now);
                s.engine.set_wall(now, day);
                let mut f = s.engine.tick(now);
                // Clock triggers that the clock passed since the last tick.
                if let Some(prev) = s.last_day.replace(day) {
                    let ids: Vec<u32> = s
                        .clocks
                        .iter()
                        .filter(|(_, at)| cablepath_showctl::trigger::clock_due(prev, day, *at))
                        .map(|(id, _)| *id)
                        .collect();
                    for id in ids {
                        f.extend(s.engine.trigger_cue(id, now));
                    }
                }
                if due {
                    f.extend(s.engine.go(now));
                }
                (f, due)
            })
            .unwrap_or_default();
        if began {
            self.timed_start.set(false);
        }
        self.fired(&fired);
        let frames = self
            .show
            .try_update_value(|s| s.lights.tick(now))
            .unwrap_or_default();
        if self.net_on.get_untracked() && !frames.is_empty() {
            crate::cue_ui::send_frames(&frames, self.net_error);
        }
        self.refresh();
    }

    fn act(self, f: impl FnOnce(&mut Engine, i64) -> Vec<Fired>) {
        let Some((now, day)) = clock() else { return };
        let fired = self
            .show
            .try_update_value(|s| {
                s.engine.set_wall(now, day);
                f(&mut s.engine, now)
            })
            .unwrap_or_default();
        self.fired(&fired);
        self.step();
    }

    pub fn go(self) {
        self.refused.set(None);
        self.act(|e, now| e.go(now));
    }

    /// Hold the countdown, or let it go on.
    pub fn pause(self) {
        self.act(|e, now| {
            if e.is_paused() {
                e.resume(now);
            } else {
                e.pause(now);
            }
            Vec::new()
        });
    }

    /// Stop what runs. Lighting levels stay as they are.
    pub fn stop(self) {
        self.stop_media();
        self.act(|e, _| {
            e.panic();
            Vec::new()
        });
    }

    /// Stop everything, pause the servers' timelines and drop every lighting level.
    pub fn panic(self) {
        self.show.update_value(|s| s.lights.clear());
        self.stop_media();
        self.act(|e, now| e.panic_pause(now));
    }

    /// Back to the first cue, nothing played.
    pub fn rewind(self) {
        self.server_notes.set(Vec::new());
        self.stop_media();
        self.act(|e, now| e.stop_all(now));
    }

    pub fn adjust(self, delta_ms: i64) {
        self.act(|e, now| {
            e.adjust(delta_ms, now);
            Vec::new()
        });
    }

    /// A key chord (the registry's canonical text) that some cue has as its
    /// hotkey: start that cue now. Says whether a cue took it.
    pub fn hotkey(self, chord: &str) -> bool {
        let ids: Vec<u32> = self.show.with_value(|s| {
            s.keys
                .iter()
                .filter(|(k, _)| k == chord)
                .map(|(_, id)| *id)
                .collect()
        });
        for id in &ids {
            let id = *id;
            self.act(move |e, now| e.trigger_cue(id, now));
        }
        !ids.is_empty()
    }

    /// Choose what the next GO starts.
    pub fn stand_by(self, cue_id: i64) {
        self.act(|e, _| {
            if let Ok(id) = u32::try_from(cue_id) {
                e.set_standby(id);
            }
            Vec::new()
        });
    }

    pub fn set_auto_next(self, on: bool) {
        self.auto_next.set(on);
        self.show.update_value(|s| s.engine.set_auto_next(on));
    }
}

#[cfg(test)]
mod trigger_tests {
    use super::*;

    #[test]
    fn clock_and_hotkey_triggers_are_indexed_and_a_broken_one_is_left_out() {
        let mut l = CueListDto::default();
        for (id, t) in [
            (1, r#"[{"kind":"hotkey","key":"F5"},{"kind":"clock","at_ms":73800000}]"#),
            (2, "{broken"),
            (3, ""),
        ] {
            l.cues.push(cablepath_app_dto::CueDto {
                id,
                triggers: t.into(),
                ..Default::default()
            });
        }
        let (clocks, keys) = index_triggers(&l);
        assert_eq!(clocks, vec![(1, 73_800_000)]);
        assert_eq!(keys, vec![("F5".to_string(), 1)]);
    }
}
