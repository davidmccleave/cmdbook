use std::collections::HashSet;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};
use fuzzy_matcher::skim::SkimMatcherV2;
use fuzzy_matcher::FuzzyMatcher;
use ratatui::widgets::ListState;

use crate::favorites;
use crate::scan::Executable;

pub enum Mode {
    Normal,
    Search,
}

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum View {
    All,
    Favorites,
}

pub struct App {
    pub all: Vec<Executable>,
    pub filtered: Vec<usize>,
    pub state: ListState,
    pub mode: Mode,
    pub view: View,
    pub query: String,
    pub favorites: HashSet<String>,
    pub should_quit: bool,
    matcher: SkimMatcherV2,
}

impl App {
    pub fn new(all: Vec<Executable>) -> Self {
        let filtered: Vec<usize> = (0..all.len()).collect();
        let mut state = ListState::default();
        if !filtered.is_empty() {
            state.select(Some(0));
        }

        Self {
            all,
            filtered,
            state,
            mode: Mode::Normal,
            view: View::All,
            query: String::new(),
            favorites: favorites::load(),
            should_quit: false,
            matcher: SkimMatcherV2::default(),
        }
    }

    pub fn on_key(&mut self, key: KeyEvent) {
        match self.mode {
            Mode::Normal => self.on_key_normal(key),
            Mode::Search => self.on_key_search(key),
        }
    }

    pub fn on_mouse(&mut self, mouse: MouseEvent) {
        match mouse.kind {
            MouseEventKind::ScrollDown => self.move_selection(3),
            MouseEventKind::ScrollUp => self.move_selection(-3),
            _ => {}
        }
    }

    fn on_key_normal(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.should_quit = true;
            }
            KeyCode::Esc => {
                if self.query.is_empty() {
                    self.should_quit = true;
                } else {
                    self.query.clear();
                    self.apply_filter();
                }
            }
            KeyCode::Char('j') | KeyCode::Down => self.move_selection(1),
            KeyCode::Char('k') | KeyCode::Up => self.move_selection(-1),
            KeyCode::Char('g') => self.select_index(0),
            KeyCode::Char('G') => self.select_index(self.filtered.len().saturating_sub(1)),
            KeyCode::PageDown => self.move_selection(10),
            KeyCode::PageUp => self.move_selection(-10),
            KeyCode::Char('d') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.move_selection(10)
            }
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.move_selection(-10)
            }
            KeyCode::Char('/') => self.mode = Mode::Search,
            KeyCode::Char('f') => self.toggle_favorite_selected(),
            KeyCode::Tab => self.toggle_view(),
            _ => {}
        }
    }

    fn on_key_search(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.should_quit = true;
            }
            KeyCode::Esc => {
                self.query.clear();
                self.apply_filter();
                self.mode = Mode::Normal;
            }
            KeyCode::Enter => self.mode = Mode::Normal,
            KeyCode::Backspace => {
                self.query.pop();
                self.apply_filter();
            }
            KeyCode::Char(c) => {
                self.query.push(c);
                self.apply_filter();
            }
            _ => {}
        }
    }

    fn move_selection(&mut self, delta: isize) {
        let len = self.filtered.len();
        if len == 0 {
            return;
        }
        let current = self.state.selected().unwrap_or(0) as isize;
        let next = (current + delta).clamp(0, len as isize - 1);
        self.state.select(Some(next as usize));
    }

    fn select_index(&mut self, idx: usize) {
        if self.filtered.is_empty() {
            self.state.select(None);
            return;
        }
        self.state.select(Some(idx.min(self.filtered.len() - 1)));
    }

    fn toggle_favorite_selected(&mut self) {
        let Some(pos) = self.state.selected() else { return };
        let Some(&idx) = self.filtered.get(pos) else { return };
        let name = self.all[idx].name.clone();

        if self.favorites.contains(&name) {
            self.favorites.remove(&name);
        } else {
            self.favorites.insert(name);
        }
        let _ = favorites::save(&self.favorites);

        self.refresh_keep_selection();
    }

    fn toggle_view(&mut self) {
        self.view = match self.view {
            View::All => View::Favorites,
            View::Favorites => View::All,
        };
        self.apply_filter();
    }

    /// The base set of indices for the current view, before the search query
    /// narrows it further.
    fn base_indices(&self) -> Vec<usize> {
        match self.view {
            View::All => (0..self.all.len()).collect(),
            View::Favorites => (0..self.all.len())
                .filter(|&i| self.favorites.contains(&self.all[i].name))
                .collect(),
        }
    }

    fn compute_filtered(&self) -> Vec<usize> {
        let base = self.base_indices();
        if self.query.is_empty() {
            return base;
        }

        let matcher = &self.matcher;
        let query = self.query.as_str();
        let all = &self.all;

        let mut scored: Vec<(i64, usize)> = base
            .into_iter()
            .filter_map(|i| {
                let exe = &all[i];
                let haystack = format!("{} {}", exe.name, exe.description);
                matcher.fuzzy_match(&haystack, query).map(|score| (score, i))
            })
            .collect();

        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| all[a.1].name.cmp(&all[b.1].name)));
        scored.into_iter().map(|(_, i)| i).collect()
    }

    /// Recompute the filtered list and jump the selection back to the top.
    /// Used when the query or the active view changes wholesale.
    fn apply_filter(&mut self) {
        self.filtered = self.compute_filtered();
        self.state.select(if self.filtered.is_empty() { None } else { Some(0) });
    }

    /// Recompute the filtered list but try to keep the same item selected
    /// (or the nearest valid position) rather than jumping to the top —
    /// used after toggling a favorite so browsing isn't disrupted.
    fn refresh_keep_selection(&mut self) {
        let prev_selected_idx = self
            .state
            .selected()
            .and_then(|pos| self.filtered.get(pos))
            .copied();

        self.filtered = self.compute_filtered();

        if self.filtered.is_empty() {
            self.state.select(None);
            return;
        }

        if let Some(prev_idx) = prev_selected_idx {
            if let Some(new_pos) = self.filtered.iter().position(|&i| i == prev_idx) {
                self.state.select(Some(new_pos));
                return;
            }
        }

        let clamped = self.state.selected().unwrap_or(0).min(self.filtered.len() - 1);
        self.state.select(Some(clamped));
    }
}
