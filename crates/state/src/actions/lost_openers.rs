use super::*;
use crate::closed::{LostOpener, Opened};

impl Tx<'_> {
    pub(super) fn keep_lost_openers(&mut self, gone: &HashSet<TabId>) {
        let tabs = self.s.tabs.values().filter_map(|t| {
            let opener = t.opener_id.as_ref().or(t.link_opener_id.as_ref())?;
            (gone.contains(&t.id) || gone.contains(opener)).then(|| LostOpener {
                opened: Opened::Tab(t.id.clone()),
                opener: opener.clone(),
                window: t.window_id.clone(),
                profile: t.profile_id.clone(),
                follows: t.opener_id.is_some(),
            })
        });
        let groups = self.s.groups.values().filter_map(|g| {
            let opener = g.pinned_opener_id.as_ref()?;
            let all_gone = g.tab_ids.iter().all(|t| gone.contains(t));
            (all_gone || gone.contains(opener)).then(|| LostOpener {
                opened: Opened::Group(g.id.clone()),
                opener: opener.clone(),
                window: g.window_id.clone(),
                profile: g.profile_id.clone(),
                follows: true,
            })
        });
        let lost: Vec<LostOpener> = tabs.chain(groups).collect();
        if lost.is_empty() {
            return;
        }
        let kept = &mut self.closed_mut().lost_openers;
        for lost in lost {
            kept.keep(lost);
        }
    }

    pub(super) fn keep_lost_openers_of_window(&mut self, w: &BrowserWindow) {
        self.keep_lost_openers(&w.tab_ids.iter().cloned().collect());
        if self.s.closed.lost_openers.is_empty() {
            return;
        }
        let keys: HashMap<TabId, TabId> = w
            .tab_ids
            .iter()
            .filter_map(|id| self.s.tabs.get(id))
            .map(|t| {
                let key = if self.s.in_pinned_container(t.id.as_str()) {
                    TabId::new(t.pin_key())
                } else {
                    t.history_key()
                };
                (t.id.clone(), key)
            })
            .collect();
        self.closed_mut()
            .lost_openers
            .rename(&w.id, &keys, &HashMap::new());
    }

    pub(super) fn give_openers_back(
        &mut self,
        window: &WindowId,
        tabs: &HashMap<TabId, TabId>,
        groups: &HashMap<GroupId, GroupId>,
    ) {
        if self.s.closed.lost_openers.is_empty() {
            return;
        }
        self.closed_mut().lost_openers.rename(window, tabs, groups);
        let state = Arc::clone(&self.s.tabs);
        let open_groups = Arc::clone(&self.s.groups);
        let open = |lost: &LostOpener| {
            state.contains_key(&lost.opener)
                && match &lost.opened {
                    Opened::Tab(id) => state.contains_key(id),
                    Opened::Group(id) => open_groups.contains_key(id),
                }
        };
        let back = self.closed_mut().lost_openers.take_open(open);
        for lost in back {
            let opener = &state[&lost.opener];
            let beside = |window: &WindowId, profile: &ProfileId| {
                opener.window_id == *window && opener.profile_id == *profile
            };
            match &lost.opened {
                Opened::Tab(id) => {
                    if beside(&state[id].window_id, &state[id].profile_id)
                        && state[id].opener_id.is_none()
                        && let Some(t) = self.tab_mut(id)
                    {
                        t.opener_id = lost.follows.then(|| lost.opener.clone());
                        t.link_opener_id = Some(lost.opener.clone());
                    }
                }
                Opened::Group(id) => {
                    if beside(&open_groups[id].window_id, &open_groups[id].profile_id)
                        && open_groups[id].pinned_opener_id.is_none()
                        && let Some(g) = self.group_mut(id)
                    {
                        g.pinned_opener_id = Some(lost.opener.clone());
                    }
                }
            }
        }
    }
}
