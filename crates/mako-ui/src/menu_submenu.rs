//! Submenu geometry, selection and inline interaction for canonical popup menus.

use mako_core::Point;

use crate::MakoApp;
use crate::events::{Key, KeyEvent, MenuItem};
use crate::resolved::{MenuGeometry, resolve_submenu};
use crate::runtime::UiSession;

impl<A: MakoApp> UiSession<A> {
    /// Whether the active popup should be hosted in an external floating window.
    /// Menus containing submenus stay inline so both panels share one input/render surface.
    pub fn popup_is_external(&self) -> bool {
        self.external_popup
            && !self
                .active_popup
                .as_ref()
                .is_some_and(|popup| popup.menu.has_submenu())
    }

    /// Geometry of the open submenu panel, when one is selected.
    pub fn open_submenu(&self) -> Option<MenuGeometry<A::Message>> {
        let row = self.open_submenu_row?;
        let parent = self.open_menu()?;
        resolve_submenu(&parent, row, self.window_size(), !self.popup_is_external())
    }

    /// Activates an enabled action row of the open submenu.
    pub fn select_submenu_row(&mut self, index: usize) -> bool {
        let Some(row) = self.open_submenu_row else {
            return false;
        };
        let Some(popup) = self.active_popup.as_ref() else {
            return false;
        };
        let Some(MenuItem::Submenu { items, .. }) = popup.menu.items.get(row) else {
            return false;
        };
        let Some(MenuItem::Action {
            enabled: true,
            on_select,
            ..
        }) = items.get(index).cloned()
        else {
            return false;
        };
        self.active_popup = None;
        self.hovered_menu_row = None;
        self.open_submenu_row = None;
        self.hovered_submenu_row = None;
        self.dispatch(on_select);
        true
    }

    pub(crate) fn handle_menu_pointer_move(&mut self, point: Point) -> Option<bool> {
        if self.popup_is_external() {
            return None;
        }
        let menu = self.open_menu()?;
        if let Some(sub) = self.open_submenu()
            && sub.bounds.contains(point)
        {
            let new_sub = sub.rows.iter().position(|(r, item)| {
                matches!(item, MenuItem::Action { enabled: true, .. }) && r.contains(point)
            });
            let changed = self.hovered_submenu_row != new_sub;
            self.hovered_submenu_row = new_sub;
            return Some(changed);
        }
        let new_row = menu.rows.iter().position(|(r, item)| {
            matches!(
                item,
                MenuItem::Action { enabled: true, .. } | MenuItem::Submenu { enabled: true, .. }
            ) && r.contains(point)
        });
        let new_open =
            new_row.filter(|&i| matches!(&menu.rows[i].1, MenuItem::Submenu { enabled: true, .. }));
        let changed = self.hovered_menu_row != new_row
            || self.open_submenu_row != new_open
            || (new_open.is_none() && self.hovered_submenu_row.is_some());
        if self.open_submenu_row != new_open {
            self.hovered_submenu_row = None;
        }
        self.hovered_menu_row = new_row;
        self.open_submenu_row = new_open;
        Some(changed)
    }

    pub(crate) fn handle_menu_left_down(&mut self, point: Point) -> Option<bool> {
        if self.popup_is_external() {
            return None;
        }
        let menu = self.open_menu()?;
        if let Some(sub) = self.open_submenu() {
            if let Some((idx, _)) = sub.rows.iter().enumerate().find(|(_, (r, item))| {
                matches!(item, MenuItem::Action { enabled: true, .. }) && r.contains(point)
            }) {
                return Some(self.select_submenu_row(idx));
            }
            if sub.bounds.contains(point) {
                return Some(true);
            }
        }
        if let Some((idx, _)) = menu.rows.iter().enumerate().find(|(_, (r, item))| {
            matches!(item, MenuItem::Action { enabled: true, .. }) && r.contains(point)
        }) {
            return Some(self.select_popup_row(idx));
        }
        if let Some(idx) = menu.rows.iter().position(|(r, item)| {
            matches!(item, MenuItem::Submenu { enabled: true, .. }) && r.contains(point)
        }) {
            self.hovered_menu_row = Some(idx);
            self.open_submenu_row = Some(idx);
            self.hovered_submenu_row = None;
            return Some(true);
        }
        self.dismiss_popup();
        Some(true)
    }

    pub(crate) fn handle_menu_key(&mut self, event: &KeyEvent) -> Option<bool> {
        self.active_popup.as_ref()?;
        match event.key {
            Key::Escape => {
                if self.close_submenu() {
                    return Some(true);
                }
                return Some(self.dismiss_popup());
            }
            Key::ArrowDown => {
                return Some(if self.submenu_is_open() {
                    self.step_submenu_focus(1)
                } else {
                    self.step_popup_focus(1)
                });
            }
            Key::ArrowUp => {
                return Some(if self.submenu_is_open() {
                    self.step_submenu_focus(-1)
                } else {
                    self.step_popup_focus(-1)
                });
            }
            Key::ArrowRight => {
                self.open_hovered_submenu();
                return Some(true);
            }
            Key::ArrowLeft => {
                self.close_submenu();
                return Some(true);
            }
            Key::Enter => {
                if self.submenu_is_open() {
                    if let Some(idx) = self.hovered_submenu_row {
                        return Some(self.select_submenu_row(idx));
                    }
                    return Some(true);
                }
                if let Some(idx) = self.hovered_menu_row {
                    let is_submenu = self.active_popup.as_ref().is_some_and(|popup| {
                        matches!(
                            popup.menu.items.get(idx),
                            Some(MenuItem::Submenu { enabled: true, .. })
                        )
                    });
                    if is_submenu {
                        self.open_submenu_row = Some(idx);
                        self.hovered_submenu_row = None;
                        return Some(true);
                    }
                    return Some(self.select_popup_row(idx));
                }
                return Some(self.dismiss_popup());
            }
            _ => {}
        }
        Some(false)
    }

    fn submenu_is_open(&self) -> bool {
        self.open_submenu_row.is_some() && self.open_submenu().is_some()
    }

    fn open_hovered_submenu(&mut self) -> bool {
        let Some(popup) = &self.active_popup else {
            return false;
        };
        let Some(row) = self.hovered_menu_row else {
            return false;
        };
        if !matches!(
            popup.menu.items.get(row),
            Some(MenuItem::Submenu { enabled: true, .. })
        ) {
            return false;
        }
        if self.open_submenu_row != Some(row) {
            self.open_submenu_row = Some(row);
            self.hovered_submenu_row = None;
        }
        true
    }

    fn close_submenu(&mut self) -> bool {
        if self.open_submenu_row.take().is_some() {
            self.hovered_submenu_row = None;
            return true;
        }
        false
    }

    fn step_submenu_focus(&mut self, delta: isize) -> bool {
        let Some(popup) = &self.active_popup else {
            return false;
        };
        let Some(row) = self.open_submenu_row else {
            return false;
        };
        let Some(MenuItem::Submenu { items, .. }) = popup.menu.items.get(row) else {
            return false;
        };
        let enabled: Vec<usize> = items
            .iter()
            .enumerate()
            .filter_map(|(i, item)| {
                matches!(item, MenuItem::Action { enabled: true, .. }).then_some(i)
            })
            .collect();
        if enabled.is_empty() {
            return false;
        }
        let next = match self
            .hovered_submenu_row
            .and_then(|cur| enabled.iter().position(|&i| i == cur))
        {
            None => {
                if delta > 0 {
                    enabled[0]
                } else {
                    *enabled.last().unwrap()
                }
            }
            Some(pos) => {
                enabled[(pos as isize + delta).rem_euclid(enabled.len() as isize) as usize]
            }
        };
        self.hovered_submenu_row = Some(next);
        true
    }

    fn step_popup_focus(&mut self, delta: isize) -> bool {
        let Some(popup) = &self.active_popup else {
            return false;
        };
        let enabled: Vec<usize> = popup
            .menu
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, it)| {
                matches!(
                    it,
                    MenuItem::Action { enabled: true, .. }
                        | MenuItem::Submenu { enabled: true, .. }
                )
                .then_some(i)
            })
            .collect();
        if enabled.is_empty() {
            return false;
        }
        let next = match self
            .hovered_menu_row
            .and_then(|c| enabled.iter().position(|&i| i == c))
        {
            None => {
                if delta > 0 {
                    enabled[0]
                } else {
                    *enabled.last().unwrap()
                }
            }
            Some(pos) => {
                enabled[(pos as isize + delta).rem_euclid(enabled.len() as isize) as usize]
            }
        };
        self.hovered_menu_row = Some(next);
        true
    }
}
