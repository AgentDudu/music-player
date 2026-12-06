//! Shell spike (option B): Dioxus Desktop with a manually virtualized list of 5,000 rows,
//! keyboard navigation, and drag-to-reorder. Exit criterion: the list scrolls without jank
//! while only ~40 rows exist in the DOM at any time.

use dioxus::prelude::*;

const ROWS: usize = 5_000; // enough to expose DOM-count problems, small enough to build fast
const ROW_HEIGHT: f64 = 32.0;
const OVERSCAN: usize = 10;

// Synthetic names only — never real track titles from a personal library.
fn track_name(i: usize) -> String {
    format!("Synthetic Track {i:05}")
}

#[component]
fn App() -> Element {
    // The list itself: index order is the play order; drag-to-reorder mutates it.
    let order = use_signal(|| (0..ROWS).collect::<Vec<usize>>());
    let mut selected = use_signal(|| 0usize);
    let mut scroll_top = use_signal(|| 0.0f64);
    let viewport_height = use_signal(|| 600.0f64);
    let drag_from = use_signal(|| None::<usize>);
    // The scroll container's mounted handle, captured once so keyboard nav can move the
    // real DOM scroll position — a signal alone never scrolls anything.
    let mut scroll_el = use_signal(|| None::<std::rc::Rc<MountedData>>);

    let total_height = order.read().len() as f64 * ROW_HEIGHT;
    let first = ((scroll_top() / ROW_HEIGHT).floor().max(0.0)) as usize;
    let visible = (viewport_height() / ROW_HEIGHT).ceil() as usize + OVERSCAN * 2;
    let last = (first + visible).min(order.read().len());

    // Keyboard navigation runs on the scroll container; it must also scroll the selection
    // into view via the real DOM scroll API, which is where naive implementations get janky.
    let onkeydown = move |ev: KeyboardEvent| {
        let current = selected();
        let next = match ev.key() {
            Key::ArrowDown | Key::Enter => (current + 1).min(ROWS - 1),
            Key::ArrowUp => current.saturating_sub(1),
            Key::Home => 0,
            Key::End => ROWS - 1,
            _ => return,
        };
        ev.stop_propagation();
        selected.set(next);
        // Scroll the newly selected row into view; the browser clamps past-the-end offsets,
        // and the resulting scroll event feeds the windowing signal below.
        if let Some(el) = scroll_el() {
            let target = next as f64 * ROW_HEIGHT;
            dioxus::prelude::spawn(async move {
                let _ = el
                    .scroll(
                        dioxus::html::geometry::PixelsVector2D::new(0.0, target),
                        ScrollBehavior::Instant,
                    )
                    .await;
            });
        }
    };

    let onscroll = move |ev: ScrollEvent| {
        scroll_top.set(ev.scroll_top());
    };

    // shortcut: viewport height is a fixed 600 px default; measure the real window only if
    // windowing proves wrong on a resized window.
    rsx! {
        div {
            style: "font-family: system-ui; height: 100vh; display: flex; flex-direction: column;",
            div {
                style: "padding: 8px; border-bottom: 1px solid #ccc;",
                "Shell spike — {ROWS} rows, {order.read().len()} rendered-window range {first}..{last}. \
                 Arrow keys / Home / End to navigate, drag rows to reorder."
            }
            div {
                style: "flex: 1; overflow-y: auto;",
                onscroll: onscroll,
                onmounted: move |ev: MountedEvent| {
                    scroll_el.set(Some(ev.data.clone()));
                },
                tabindex: "0",
                onkeydown: onkeydown,
                div {
                    style: "height: {total_height}px; position: relative;",
                    for pos in first..last {
                        {
                            let track = order.read()[pos];
                            let is_selected = selected() == pos;
                            // The style must be built outside the string literal; rsx does not
                            // evaluate Rust expressions inside attribute strings.
                            let row_style = if is_selected {
                                format!("position: absolute; top: {}px; height: {}px; width: 100%; padding: 0 8px; line-height: {}px; box-sizing: border-box; background: #3b82f6; color: white;", pos as f64 * ROW_HEIGHT, ROW_HEIGHT, ROW_HEIGHT)
                            } else {
                                format!("position: absolute; top: {}px; height: {}px; width: 100%; padding: 0 8px; line-height: {}px; box-sizing: border-box; background: transparent; color: black;", pos as f64 * ROW_HEIGHT, ROW_HEIGHT, ROW_HEIGHT)
                            };
                            let onclick = {
                                let mut selected = selected;
                                move |_| selected.set(pos)
                            };
                            let ondragstart = {
                                let mut drag_from = drag_from;
                                move |_| drag_from.set(Some(pos))
                            };
                            let ondragover = move |ev: DragEvent| ev.prevent_default();
                            let ondrop = {
                                let mut order = order;
                                let mut drag_from = drag_from;
                                let mut selected = selected;
                                move |ev: DragEvent| {
                                    ev.prevent_default();
                                    if let Some(from) = drag_from() {
                                        if from != pos {
                                            let mut list = order.write();
                                            let item = list.remove(from);
                                            list.insert(pos, item);
                                        }
                                        drag_from.set(None);
                                        selected.set(pos);
                                    }
                                }
                            };
                            rsx! {
                                div {
                                    key: "{track}",
                                    draggable: "true",
                                    onclick: onclick,
                                    ondragstart: ondragstart,
                                    ondragover: ondragover,
                                    ondrop: ondrop,
                                    style: "{row_style}",
                                    "{track_name(track)}"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn main() {
    // On Windows the native file-drop handler hijacks HTML5 drag events (dioxus#3680,
    // same paradox as tauri#15138); disabling it is what makes row drag-to-reorder work.
    dioxus::LaunchBuilder::new()
        .with_cfg(dioxus::desktop::Config::new().with_disable_drag_drop_handler(true))
        .launch(App);
}
