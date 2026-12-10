use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use gpui::{AnyElement, App, AppContext, Context, Entity, EntityId, IntoElement, ParentElement, Render, StyleRefinement, Styled, Subscription, WeakEntity, Window, div};

use crate::app::PhoenixApp;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Rail,
    Sidebar,
    Pane,
    Picker,
    Members,
    Messages,
}

pub struct Region {
    app: WeakEntity<PhoenixApp>,
    kind: Kind,
    _watch: Subscription,
}

pub struct Regions {
    rail: Entity<Region>,
    sidebar: Entity<Region>,
    pane: Entity<Region>,
    picker: Entity<Region>,
    members: Entity<Region>,
    messages: Entity<Region>,
}

thread_local! {
    static USED: RefCell<Vec<EntityId>> = const { RefCell::new(Vec::new()) };
    static RENDERED: RefCell<Vec<EntityId>> = const { RefCell::new(Vec::new()) };
    static KEPT: RefCell<Vec<EntityId>> = const { RefCell::new(Vec::new()) };
    static CHILDREN: RefCell<HashMap<Option<EntityId>, Vec<EntityId>>> = RefCell::new(HashMap::new());
    static PARENT: Cell<Option<EntityId>> = const { Cell::new(None) };
}

fn region(app: &Entity<PhoenixApp>, kind: Kind, cx: &mut Context<PhoenixApp>) -> Entity<Region> {
    let weak = app.downgrade();
    let app = app.clone();
    cx.new(move |cx| Region { app: weak, kind, _watch: cx.observe(&app, |_, _, cx| cx.notify()) })
}

impl Regions {
    pub fn new(cx: &mut Context<PhoenixApp>) -> Self {
        let app = cx.entity();
        Self {
            rail: region(&app, Kind::Rail, cx),
            sidebar: region(&app, Kind::Sidebar, cx),
            pane: region(&app, Kind::Pane, cx),
            picker: region(&app, Kind::Picker, cx),
            members: region(&app, Kind::Members, cx),
            messages: region(&app, Kind::Messages, cx),
        }
    }

    pub fn rail(&self) -> AnyElement {
        let w = crate::theme::m::server_bar_w();
        place(&self.rail, StyleRefinement::default().w(crate::theme::z(w)).flex_none().h_full())
    }

    pub fn sidebar(&self) -> AnyElement {
        let w = crate::ui::sidebar_resize::width() + crate::theme::m::sidebar_extra_w();
        place(&self.sidebar, StyleRefinement::default().w(crate::theme::z(w)).flex_none().h_full())
    }

    pub fn pane(&self) -> AnyElement {
        place(&self.pane, StyleRefinement::default().flex_1().min_w_0().h_full())
    }

    pub fn members(&self) -> AnyElement {
        let w = crate::theme::z(crate::theme::m::member_list_w() + phoenix_ui_kit::viewport::hairline_css());
        place(&self.members, StyleRefinement::default().w(w).flex_none().h_full())
    }

    pub fn messages(&self) -> AnyElement {
        place(&self.messages, StyleRefinement::default().flex_1().min_h_0().mb(crate::theme::z(-16.)))
    }

    pub fn picker(&self) -> AnyElement {
        place(&self.picker, StyleRefinement::default().absolute().inset_0())
    }
}

fn place(view: &Entity<Region>, style: StyleRefinement) -> AnyElement {
    let id = view.entity_id();
    USED.with_borrow_mut(|u| u.push(id));
    CHILDREN.with_borrow_mut(|c| c.entry(PARENT.get()).or_default().push(id));
    view.clone().cached(style).into_any_element()
}

pub fn begin_frame() -> bool {
    let full = USED.with_borrow(|u| RENDERED.with_borrow(|r| u.iter().all(|id| r.contains(id))));
    CHILDREN.with_borrow_mut(|c| {
        KEPT.with_borrow_mut(|k| {
            k.clear();
            let mut stack: Vec<EntityId> = c.get(&None).cloned().unwrap_or_default();
            while let Some(id) = stack.pop() {
                if !k.contains(&id) {
                    k.push(id);
                    stack.extend(c.get(&Some(id)).into_iter().flatten().copied());
                }
            }
        });
        c.remove(&None);
    });
    USED.with_borrow_mut(|u| u.clear());
    RENDERED.with_borrow_mut(|r| r.clear());
    full
}

pub fn notify_rows(app: &Entity<PhoenixApp>, cx: &mut App) {
    let views = app.read(cx).regions.as_ref().map(|r| [r.messages.clone(), r.pane.clone()]);
    match views {
        Some(views) => views.iter().for_each(|v| v.update(cx, |_, cx| cx.notify())),
        None => app.update(cx, |_, cx| cx.notify()),
    }
}

pub fn notify_members(app: &Entity<PhoenixApp>, cx: &mut App) {
    let members = app.read(cx).regions.as_ref().map(|r| r.members.clone());
    match members {
        Some(members) => members.update(cx, |_, cx| cx.notify()),
        None => app.update(cx, |_, cx| cx.notify()),
    }
}

pub fn notify_picker(app: &PhoenixApp, cx: &mut App) -> bool {
    let Some(picker) = app.regions.as_ref().map(|r| r.picker.clone()) else { return false };
    picker.update(cx, |_, cx| cx.notify());
    true
}

pub fn kept(view: EntityId) -> bool {
    KEPT.with_borrow(|k| k.contains(&view))
}

impl Render for Region {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let id = cx.entity_id();
        RENDERED.with_borrow_mut(|r| r.push(id));
        CHILDREN.with_borrow_mut(|c| c.remove(&Some(id)));
        crate::ui::chat::selection::begin_view(id);
        crate::ui::context_menu::begin_view(id);
        let Some(app) = self.app.upgrade() else { return div().into_any_element() };
        let parent = PARENT.replace(Some(id));
        let kind = self.kind;
        let el = app.update(cx, |app, cx| match kind {
            Kind::Rail => crate::ui::server_bar::render(app, cx).into_any_element(),
            Kind::Sidebar => crate::ui::sidebar::render(app, cx),
            Kind::Pane => div().size_full().flex().child(crate::ui::home::main_pane(app, window, cx)).into_any_element(),
            Kind::Members => crate::ui::members::render(app, cx).into_any_element(),
            Kind::Picker => div().size_full().children(crate::ui::pickers::cached_picker(app, window, cx)).into_any_element(),
            Kind::Messages => crate::ui::chat::messages(app, cx).size_full().into_any_element(),
        });
        PARENT.set(parent);
        crate::media::lru::scope(el)
    }
}
