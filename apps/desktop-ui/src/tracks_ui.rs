//! "Pistes": the cables of the project drawn as clips on tracks, against a
//! length ruler (the arrangement of a video editor's timeline, with length in
//! place of time). Every text is a core value. The only arithmetic here is
//! display geometry: how wide a clip is drawn. No sum made here is ever shown
//! as a length.

use crate::components::{RouteEntry, shows_resolved, state_label, unresolved, untraced_state};
use crate::format::{UnitMode, format_length};
use crate::i18n::tr;
use crate::schedule_tabs::{group_by_type, group_label};
use crate::takeoff::{haystack, row_visible};
use crate::workspace_state::TakeoffFilter;
use cablepath_app_dto::{CalculationResultDto, ContributionSourceDto};
use leptos::prelude::*;

/// Free room kept right of the longest clip, for its length text.
const HEADROOM: f64 = 1.18;
/// Most ruler marks drawn (zero not counted).
const MAX_TICKS: i64 = 10;
const UM_PER_FOOT: i64 = 304_800;
const UM_PER_METRE: i64 = 1_000_000;

/// Drawn extent of a cable: its known terms or its stock pieces, whichever is
/// longer. Geometry only.
fn drawn_um(r: &CalculationResultDto) -> i64 {
    let known = r
        .contributions
        .iter()
        .fold(0_i64, |a, c| a.saturating_add(c.length_um.max(0)));
    known.max(r.stock.total_um().unwrap_or(0))
}

/// The length the full ruler stands for, in µm (never zero).
pub fn ruler_span(entries: &[RouteEntry]) -> f64 {
    let longest = entries
        .iter()
        .filter(|e| e.traced)
        .map(|e| drawn_um(&e.result))
        .max()
        .unwrap_or(0);
    if longest <= 0 {
        return (UM_PER_METRE * 10) as f64;
    }
    longest as f64 * HEADROOM
}

/// Round marks along `span_um`: position in µm and text, in whole feet or
/// whole metres, at most [`MAX_TICKS`] after zero.
pub fn ruler_ticks(span_um: f64, imperial: bool) -> Vec<(i64, String)> {
    let (unit, name) = if imperial {
        (UM_PER_FOOT, "ft")
    } else {
        (UM_PER_METRE, "m")
    };
    let units = (span_um / unit as f64).floor().max(0.0) as i64;
    let mut step = 1_i64;
    // 1, 2, 5, 10, 20, 50...
    let mut next = [2, 5, 10].into_iter().cycle();
    let mut decade = 1_i64;
    while units / step > MAX_TICKS {
        let m = next.next().unwrap_or(10);
        step = decade * m;
        if m == 10 {
            decade *= 10;
        }
    }
    (0..=units / step)
        .map(|i| (i * step * unit, format!("{} {name}", i * step)))
        .collect()
}

/// Width of one ruler division (its minor marks are drawn by the stylesheet).
fn step_pct(ticks: &[(i64, String)], span: f64) -> String {
    pct(ticks.get(1).map_or(0, |t| t.0), span)
}

fn pct(um: i64, span: f64) -> String {
    format!("{:.3}%", 100.0 * um.max(0) as f64 / span)
}

/// The clips of one cable: a block per term, then a hatched block per segment
/// that has no length. A cable that was never traced has no clip at all.
fn lane(e: &RouteEntry, span: f64, units: Signal<UnitMode>) -> AnyView {
    if let Some(state) = untraced_state(e) {
        return view! { <span class="trk-none">{state_label(state)}</span> }.into_any();
    }
    let r = &e.result;
    let clips = r
        .contributions
        .iter()
        .map(|c| {
            let class = match c.source {
                ContributionSourceDto::Segment { .. } => "clip seg",
                ContributionSourceDto::Rule { .. } => "clip rule",
            };
            let (um, label) = (c.length_um, c.label.clone());
            let title = {
                let label = label.clone();
                move || format!("{label} : {}", format_length(um, units.get()))
            };
            view! {
                <span class=class style:width=pct(um, span) title=title><span class="clip-name">{label}</span></span>
            }
        })
        .collect_view();
    let gaps = r
        .unresolved_segments
        .iter()
        .map(|u| {
            view! { <span class="clip gap" title=u.reason.clone()><span class="clip-name">{u.segment_id.clone()}</span></span> }
        })
        .collect_view();
    let end = match r.required_length_um.filter(|_| shows_resolved(r)) {
        Some(um) => {
            view! { <span class="trk-len" data-testid="track-length">{move || format_length(um, units.get())}</span> }
                .into_any()
        }
        None => {
            view! { <span class="trk-len unresolved" data-testid="track-unresolved">{unresolved()}</span> }
                .into_any()
        }
    };
    let pieces = r
        .stock
        .pieces_um()
        .into_iter()
        .map(|um| {
            view! {
                <span class="reel" style:width=pct(um, span)
                    title=move || format!("{} : {}", tr("Longueur de stock"), format_length(um, units.get()))>{move || format_length(um, units.get())}</span>
            }
        })
        .collect_view();
    view! {
        <div class="trk-clips">{clips}{gaps}{end}</div>
        <div class="trk-reels">{pieces}</div>
    }
    .into_any()
}

/// The cables of each department in the project's order, then those without
/// one; a department with no cable is left out. Display grouping only.
pub fn department_groups(
    entries: &[RouteEntry],
    depts: &[cablepath_app_dto::CableDepartmentDto],
    assigned: &std::collections::HashMap<String, String>,
) -> Vec<(Option<cablepath_app_dto::CableDepartmentDto>, Vec<RouteEntry>)> {
    let mut groups: Vec<(Option<cablepath_app_dto::CableDepartmentDto>, Vec<RouteEntry>)> =
        depts.iter().map(|d| (Some(d.clone()), Vec::new())).collect();
    groups.push((None, Vec::new()));
    let last = groups.len() - 1;
    for e in entries {
        let at = assigned
            .get(&e.route_id)
            .and_then(|k| depts.iter().position(|d| &d.key == k))
            .unwrap_or(last);
        groups[at].1.push(e.clone());
    }
    groups.retain(|(_, v)| !v.is_empty());
    groups
}

#[component]
pub fn TracksTab(
    entries: Vec<RouteEntry>,
    units: Signal<UnitMode>,
    selected: Signal<Option<String>>,
    on_select: Callback<String>,
    filter: Signal<TakeoffFilter>,
    query: Signal<String>,
) -> impl IntoView {
    if entries.is_empty() {
        return view! { <p class="muted tk-empty" data-testid="tab-tracks-empty">{tr("Aucun c\u{e2}ble. Tracez un parcours sur le plan : il appara\u{ee}t ici.")}</p> }.into_any();
    }
    let span = ruler_span(&entries);
    let ticks = Memo::new(move |_| ruler_ticks(span, units.get().is_imperial()));
    // End of the selected cable, from the core's own total.
    let ends: Vec<(String, i64)> = entries
        .iter()
        .filter(|e| e.traced && shows_resolved(&e.result))
        .filter_map(|e| Some((e.route_id.clone(), e.result.required_length_um?)))
        .collect();
    let head = Memo::new(move |_| {
        let id = selected.get()?;
        ends.iter().find(|(i, _)| *i == id).map(|(_, um)| *um)
    });
    let by_dept = RwSignal::new(false);
    // One block of cables under a title; the rows and filters are the same
    // whichever way the cables are grouped.
    let block = move |title: AnyView, mine: Vec<RouteEntry>, testid: &'static str, key: String| {
        let keys: Vec<(bool, String)> = mine
            .iter()
            .map(|e| (shows_resolved(&e.result), haystack(e)))
            .collect();
        let none_shown = move || {
            let (f, q) = (filter.get(), query.get());
            !keys.iter().any(|(ok, h)| row_visible(f, &q, *ok, h))
        };
        let count = mine.len();
        let rows = mine
            .into_iter()
            .map(|e| {
                let ok = shows_resolved(&e.result);
                let hay = haystack(&e);
                let (cur, cur2, click) = (e.route_id.clone(), e.route_id.clone(), e.route_id.clone());
                let ends = match (&e.from, &e.to) {
                    (Some(a), Some(b)) => format!("{a} \u{2192} {b}"),
                    _ => e.label.clone(),
                };
                view! {
                    <li class="trk" data-testid="track" data-track=e.route_id.clone()
                        class:sel=move || selected.with(|s| s.as_deref() == Some(cur.as_str()))
                        class:hidden=move || !row_visible(filter.get(), &query.get(), ok, &hay)
                        on:click=move |_| on_select.run(click.clone())>
                        <button type="button" class="trk-head" title=ends.clone()
                            aria-current=move || selected.with(|s| s.as_deref() == Some(cur2.as_str())).then_some("true")>
                            <span class=if ok { "dot ok" } else { "dot bad" } aria-hidden="true"></span>
                            <span class="trk-id">{e.route_id.clone()}</span>
                            <span class="trk-ends">{ends.clone()}</span>
                        </button>
                        <div class="trk-lane">{lane(&e, span, units)}</div>
                    </li>
                }
            })
            .collect_view();
        view! {
            <li class="trk-group" class:hidden=none_shown data-testid=testid data-group=key>
                <p class="trk-type">{title}<span class="muted">{count}</span></p>
                <ul>{rows}</ul>
            </li>
        }
    };
    let by_type_entries = entries.clone();
    let type_groups = move || group_by_type(&by_type_entries)
        .into_iter()
        .map(|g| {
            let mine: Vec<RouteEntry> = g
                .cables
                .iter()
                .filter_map(|(id, _)| by_type_entries.iter().find(|e| &e.route_id == id).cloned())
                .collect();
            let name = group_label(&g.name);
            block(view! { <span>{name}</span> }.into_any(), mine, "trk-type-group", g.name.clone())
        })
        .collect_view();
    // Per department, in the project's order, then the cables without one.
    // The department comes from the workspace; without one, all are "none".
    let ws = use_context::<crate::workspace_state::Workspace>();
    let (depts, assigned) = ws.map_or_else(
        || (Vec::new(), Default::default()),
        |ws| (ws.departments.get_untracked(), ws.route_depts.get_untracked()),
    );
    let dept_groups = department_groups(&entries, &depts, &assigned);
    let dept_blocks = move || dept_groups
        .clone()
        .into_iter()
        .map(|(d, mine)| {
            let (key, title) = match d {
                Some(d) => {
                    let (key, name, color) = (d.key.clone(), crate::department_ui::dept_name(&d), d.color.clone());
                    (
                    key,
                    view! {
                        <span><span class="dept-swatch" style:background=color></span>" "{name}</span>
                    }
                    .into_any(),
                    )
                }
                None => (
                    String::new(),
                    view! { <span>{tr("Sans d\u{e9}partement")}</span> }.into_any(),
                ),
            };
            block(title, mine, "trk-dept-group", key)
        })
        .collect_view();
    view! {
        <div class="tracks" data-testid="tab-tracks">
            <div class="trk-by" role="group" aria-label=tr("Regrouper les pistes")>
                <button type="button" class="btn compact" data-testid="trk-by-type"
                    class:active=move || !by_dept.get() on:click=move |_| by_dept.set(false)>{tr("Par type")}</button>
                <button type="button" class="btn compact" data-testid="trk-by-dept"
                    class:active=move || by_dept.get() on:click=move |_| by_dept.set(true)>{tr("Par d\u{e9}partement")}</button>
            </div>
            <div class="trk-ruler">
                <span class="trk-corner">
                    {move || head.get().map(|um| view! { <span class="trk-now">{format_length(um, units.get())}</span> })}
                </span>
                <div class="trk-scale">
                    {move || ticks.get().into_iter().map(|(um, t)| view! { <span class="tick" style:left=pct(um, span) style:width=step_pct(&ticks.get(), span)>{t}</span> }).collect_view()}
                    {move || head.get().map(|um| view! {
                        <span class="playhead-cap" data-testid="track-playhead" style:left=pct(um, span)></span>
                    })}
                </div>
            </div>
            <div class="trk-body">
                <div class="trk-grid" aria-hidden="true">
                    {move || ticks.get().into_iter().map(|(um, _)| view! { <span class="gridline" style:left=pct(um, span)></span> }).collect_view()}
                    {move || head.get().map(|um| view! { <span class="playhead" style:left=pct(um, span)></span> })}
                </div>
                <ul>{move || if by_dept.get() { dept_blocks().into_any() } else { type_groups().into_any() }}</ul>
            </div>
        </div>
    }
    .into_any()
}
