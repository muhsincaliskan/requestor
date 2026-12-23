use eframe::egui::epaint::ClippedShape;
use eframe::egui::{Context, Event, Id, Modifiers, PointerButton, Pos2, Shape};

use super::super::{follow, nodes};
use super::*;
use crate::state::Action;

const FIRST: &str = "First";
const SECOND: &str = "Second";
const TARGET: &str = "Target";
const REQUESTS: usize = 60;
const WIDTH: f32 = 280.0;
const NOW: f64 = 1.0;
const NESTED_OFFSET: (f32, f32) = (16.0, 28.0);

struct Sidebar {
    ctx: Context,
    state: AppState,
}

impl Sidebar {
    fn new() -> Self {
        let mut workspace = Workspace::default();
        workspace.add_collection(collection(FIRST));
        workspace.add_collection(collection(SECOND));
        let loaded = LoadedWorkspace {
            workspace,
            ..LoadedWorkspace::default()
        };
        let mut sidebar = Sidebar {
            ctx: context(),
            state: AppState::new(loaded, WorkspaceStore::new(STORE_ROOT)),
        };
        sidebar.draw();
        sidebar
    }

    fn collection(&self, name: &str) -> &Collection {
        let mut collections = self.state.workspace.collections.iter();
        collections.find(|entry| entry.info.name == name).unwrap()
    }

    fn node(&self, name: &str) -> Id {
        nodes::collection(self.collection(name))
    }

    fn folder(&self, name: &str) -> Id {
        let collection = self.collection(name);
        let folder = collection.item[0].id.as_deref().unwrap();
        nodes::folder(collection, folder)
    }

    fn is_open(&self, id: Id) -> bool {
        nodes::is_open(&self.ctx, id)
    }

    fn filter(&mut self, text: &str) {
        self.ctx
            .data_mut(|data| data.insert_temp(Id::new(FILTER_ID), text.to_string()));
        self.draw();
    }

    fn open_target(&mut self, name: &str) {
        let collection = self.collection(name);
        let item = collection.item[0].children().last().unwrap();
        let action = Action::OpenItem {
            collection_id: collection.id().to_string(),
            item_id: item.id.clone().unwrap(),
        };
        self.state.apply(action, NOW);
        self.draw();
    }

    fn frame(&mut self, events: Vec<Event>) -> (Vec<ClippedShape>, Vec<Action>) {
        let mut actions = Vec::new();
        let input = RawInput { events, ..input() };
        let mut output = self.ctx.run_ui(input, |ui| {
            ui.allocate_ui(vec2(WIDTH, SCREEN.1), |ui| {
                super::super::show(ui, &mut self.state, &mut actions);
            });
        });
        output.textures_delta.clear();
        (output.shapes, actions)
    }

    fn drag(&mut self, from: Pos2, to: Pos2) -> Vec<Action> {
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(from)]);
        self.frame(vec![button(from, true)]);
        self.frame(vec![Event::PointerMoved(to)]);
        self.frame(vec![Event::PointerMoved(to)]);
        self.frame(vec![button(to, false)]).1
    }

    fn click(&mut self, at: Pos2) {
        for action in self.drag(at, at) {
            self.state.apply(action, NOW);
        }
        self.draw();
    }

    fn click_text(&mut self, text: &str) {
        let at = self.position_of(text);
        self.click(at);
    }

    fn position_of(&mut self, wanted: &str) -> Pos2 {
        let (shapes, _) = self.frame(Vec::new());
        shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                Shape::Text(text) if text.galley.text().contains(wanted) => {
                    Some(text.pos + text.galley.size() / 2.0)
                }
                _ => None,
            })
            .unwrap()
    }

    fn draw(&mut self) -> Vec<String> {
        let mut visible = Vec::new();
        for _ in 0..SETTLING_FRAMES {
            let (shapes, _) = self.frame(Vec::new());
            visible = shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    Shape::Text(text) if clipped.clip_rect.contains(text.pos) => {
                        Some(text.galley.text().to_string())
                    }
                    _ => None,
                })
                .collect();
        }
        visible
    }
}

fn collection(name: &str) -> Collection {
    let mut collection = Collection::new(name);
    let folder = collection
        .add_item(None, Item::folder(name.to_string(), Vec::new()))
        .unwrap();
    for index in 0..REQUESTS {
        let last = index + 1 == REQUESTS;
        let title = if last {
            format!("{TARGET} {name}")
        } else {
            format!("{name} {index}")
        };
        let request = Request::new("GET", Url::Raw("https://x.test".to_string()));
        collection.add_item(Some(&folder), Item::for_request(title, request));
    }
    collection
}

fn shows(texts: &[String], wanted: &str) -> bool {
    texts.iter().any(|text| text.contains(wanted))
}

#[test]
fn clearing_the_filter_leaves_collections_as_they_were() {
    let mut sidebar = Sidebar::new();
    sidebar.filter(TARGET);
    sidebar.filter("");
    assert!(!sidebar.is_open(sidebar.node(FIRST)));
    assert!(!sidebar.is_open(sidebar.node(SECOND)));
}

#[test]
fn opening_a_request_scrolls_to_it() {
    let mut sidebar = Sidebar::new();
    sidebar.open_target(SECOND);
    assert!(sidebar.is_open(sidebar.folder(SECOND)));
    assert!(shows(&sidebar.draw(), &format!("{TARGET} {SECOND}")));
}

#[test]
fn following_closes_the_collection_it_opened_before() {
    let mut sidebar = Sidebar::new();
    sidebar.open_target(FIRST);
    sidebar.open_target(SECOND);
    assert!(!sidebar.is_open(sidebar.node(FIRST)));
    assert!(sidebar.is_open(sidebar.node(SECOND)));
}

#[test]
fn a_collection_the_user_opened_stays_open() {
    let mut sidebar = Sidebar::new();
    let first = sidebar.node(FIRST);
    sidebar.click_text(FIRST);
    assert!(sidebar.is_open(first));
    sidebar.open_target(FIRST);
    sidebar.open_target(SECOND);
    assert!(sidebar.is_open(first));
    assert!(!sidebar.is_open(sidebar.folder(FIRST)));
}

#[test]
fn a_collapsed_tree_stays_collapsed_until_the_request_is_located() {
    let mut sidebar = Sidebar::new();
    sidebar.open_target(SECOND);
    follow::collapse_all(&sidebar.ctx, &sidebar.state.workspace.collections);
    sidebar.draw();
    assert!(!sidebar.is_open(sidebar.node(SECOND)));
    follow::locate_again(&sidebar.ctx);
    assert!(shows(&sidebar.draw(), &format!("{TARGET} {SECOND}")));
}

#[test]
fn clearing_the_filter_returns_to_the_open_request() {
    let mut sidebar = Sidebar::new();
    sidebar.filter(TARGET);
    sidebar.open_target(SECOND);
    follow::scroll_again(&sidebar.ctx);
    sidebar.filter("");
    assert!(shows(&sidebar.draw(), &format!("{TARGET} {SECOND}")));
    assert!(!sidebar.is_open(sidebar.node(FIRST)));
}

#[test]
fn reopening_a_followed_collection_makes_it_the_users() {
    let mut sidebar = Sidebar::new();
    sidebar.open_target(FIRST);
    follow::collapse_all(&sidebar.ctx, &sidebar.state.workspace.collections);
    sidebar.draw();
    sidebar.click_text(FIRST);
    sidebar.open_target(SECOND);
    assert!(sidebar.is_open(sidebar.node(FIRST)));
}

#[test]
fn switching_to_a_request_in_an_open_collection_closes_the_followed_one() {
    let mut sidebar = Sidebar::new();
    sidebar.open_target(FIRST);
    sidebar.click_text(SECOND);
    let folder = sidebar.folder(SECOND);
    nodes::set_open_at_once(&sidebar.ctx, folder, true);
    sidebar.open_target(SECOND);
    assert!(!sidebar.is_open(sidebar.node(FIRST)));
}

#[test]
fn choosing_a_visible_request_never_moves_the_tree() {
    let mut sidebar = Sidebar::new();
    sidebar.open_target(FIRST);
    sidebar.click_text(SECOND);
    let folder = sidebar.folder(SECOND);
    nodes::set_open_at_once(&sidebar.ctx, folder, true);
    follow::chosen_in_tree(&sidebar.ctx);
    sidebar.open_target(SECOND);
    assert!(sidebar.is_open(sidebar.node(FIRST)));
}

#[test]
fn a_folder_dropped_on_its_collection_moves_to_the_root() {
    let mut sidebar = Sidebar::new();
    sidebar.click_text(FIRST);
    let root = sidebar.position_of(FIRST);
    let folder = root + vec2(NESTED_OFFSET.0, NESTED_OFFSET.1);
    let actions = sidebar.drag(folder, root);
    assert!(matches!(
        actions.as_slice(),
        [Action::MoveItem {
            parent_id: None,
            ..
        }]
    ));
}
