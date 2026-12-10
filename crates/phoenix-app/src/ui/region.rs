use std::cell::RefCell;

use gpui::{AnyElement, App, AppContext, Context, Entity, EntityId, IntoElement, ParentElement, Render, StyleRefinement, Styled, Subscription, WeakEntity, Window, div};

use crate::app::PhoenixApp;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Rail,
    Sidebar,
    Pane,
    Messages,
    Picker,
    Members,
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
    messages: Entity<Region>,
    picker: Entity<Region>,
    members: Entity<Region>,
}

thread_local! {
    static USED: RefCell<Vec<EntityId>> = const { RefCell::new(Vec::new()) };
    static RENDERED: RefCell<Vec<EntityId>> = const { RefCell::new(Vec::new()) };
    static KEPT: RefCell<Vec<EntityId>> = const { RefCell::new(Vec::new()) };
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
            messages: region(&app, Kind::Messages, cx),
            picker: region(&app, Kind::Picker, cx),
            members: region(&app, Kind::Members, cx),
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

    pub fn messages(&self) -> AnyElement {
        place(&self.messages, StyleRefinement::default().size_full())
    }

    pub fn members(&self) -> AnyElement {
        let w = crate::theme::z(crate::theme::m::member_list_w() + phoenix_ui_kit::viewport::hairline_css());
        place(&self.members, StyleRefinement::default().w(w).flex_none().h_full())
    }

    pub fn picker(&self) -> AnyElement {
        place(&self.picker, StyleRefinement::default().absolute().inset_0())
    }
}

fn place(view: &Entity<Region>, style: StyleRefinement) -> AnyElement {
    let id = view.entity_id();
    USED.with_borrow_mut(|u| u.push(id));
    view.clone().cached(style).into_any_element()
}

pub fn begin_frame() -> bool {
    let full = USED.with_borrow(|u| RENDERED.with_borrow(|r| u.iter().all(|id| r.contains(id))));
    USED.with_borrow_mut(|u| KEPT.with_borrow_mut(|k| std::mem::swap(u, k)));
    USED.with_borrow_mut(|u| u.clear());
    RENDERED.with_borrow_mut(|r| r.clear());
    full
}

pub fn notify_pane(app: &Entity<PhoenixApp>, cx: &mut App) {
    let views = app.read(cx).regions.as_ref().map(|r| (r.pane.clone(), r.messages.clone()));
    match views {
        Some((pane, messages)) => {
            messages.update(cx, |_, cx| cx.notify());
            pane.update(cx, |_, cx| cx.notify());
        }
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
        crate::ui::chat::selection::begin_view(id);
        crate::ui::context_menu::begin_view(id);
        let Some(app) = self.app.upgrade() else { return div().into_any_element() };
        let kind = self.kind;
        let el = app.update(cx, |app, cx| match kind {
            Kind::Rail => crate::ui::server_bar::render(app, cx).into_any_element(),
            Kind::Sidebar => crate::ui::sidebar::render(app, cx),
            Kind::Pane => div().size_full().flex().child(crate::ui::home::main_pane(app, window, cx)).into_any_element(),
            Kind::Messages => crate::ui::chat::message_list(app, cx),
            Kind::Members => crate::ui::members::render(app, cx).into_any_element(),
            Kind::Picker => div().size_full().children(crate::ui::pickers::cached_picker(app, window, cx)).into_any_element(),
        });
        crate::media::lru::tracked(kind as usize + 1, crate::media::lru::scope(el)).into_any_element()
    }
}
