use eframe::egui::{Align, Context, Id, Response};
use requestor_core::collection::Collection;

use super::{filter_row, nodes};

const REVEAL_ID: &str = "sidebar-reveal";

pub fn reveal_collection(ctx: &Context, collection: &Collection) {
    filter_row::clear(ctx);
    let node = nodes::collection(collection);
    nodes::set_open_at_once(ctx, node, true);
    ctx.data_mut(|data| data.insert_temp(Id::new(REVEAL_ID), node));
    ctx.request_repaint();
}

pub(super) fn scroll_if_revealed(response: &Response, node: Id) {
    let key = Id::new(REVEAL_ID);
    let revealed = response.ctx.data(|data| data.get_temp::<Id>(key));
    if revealed == Some(node) {
        response.scroll_to_me(Some(Align::Min));
        response.ctx.data_mut(|data| data.remove::<Id>(key));
    }
}
